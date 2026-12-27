//! IBus Engine Implementation with zbus

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{debug, info};
use zbus::interface;
use zbus::zvariant::{StructureBuilder, Value};

use lekhani_core::{
    ActiveLayoutType, InputSession, KeycodeMapper, MODIFIER_ALT_GR, MODIFIER_SHIFT, VC_UNKNOWN,
};
use lekhani_settings::{ConfigManager, LayoutManager};

// Special IBus Key Values
const IBUS_KEY_BACKSPACE: u32 = 0xff08;
const IBUS_KEY_RETURN: u32 = 0xff0d;
const IBUS_KEY_KP_ENTER: u32 = 0xff8d;
const IBUS_KEY_SPACE: u32 = 0x0020;
const IBUS_KEY_ESCAPE: u32 = 0xff1b;
const IBUS_KEY_LEFT: u32 = 0xff51;
const IBUS_KEY_UP: u32 = 0xff52;
const IBUS_KEY_RIGHT: u32 = 0xff53;
const IBUS_KEY_DOWN: u32 = 0xff54;
const IBUS_KEY_TAB: u32 = 0xff09;
const IBUS_KEY_ALT_R: u32 = 0xffea;
const IBUS_KEY_ISO_LEVEL3_SHIFT: u32 = 0xfe03;
const IBUS_KEY_1: u32 = 0x0031;
const IBUS_KEY_5: u32 = 0x0035;
const IBUS_KEY_KP_1: u32 = 0xffb1;
const IBUS_KEY_KP_5: u32 = 0xffb5;
const IBUS_RELEASE_MASK: u32 = 1 << 30;

// IBusEnginePreeditFocusMode
const IBUS_ENGINE_PREEDIT_CLEAR: u32 = 0;
const IBUS_ENGINE_PREEDIT_COMMIT: u32 = 1;

// IBusOrientation
const IBUS_ORIENTATION_SYSTEM: i32 = 2;

const IBUS_LOOKUP_PAGE_SIZE: u32 = 5;

pub fn map_engine_name_to_layout(engine_name: &str) -> Option<&'static str> {
    match engine_name {
        "lekhani-lps" => Some("Lekhani Phonetic (LPS)"),
        "lekhani-avro" => Some("Avro Phonetic"),
        "lekhani-probaho" => Some("Lekhani Probaho"),
        "lekhani-national" | "lekhani-jatiya" => Some("National (Jatiya)"),
        "lekhani-probhat" => Some("Probhat"),
        "lekhani-unijoy" => Some("UniJoy"),
        _ => None,
    }
}

// IBusInputPurpose / IBusInputHints / IBusCapabilite values
const IBUS_PURPOSE_URL: u32 = 5;
const IBUS_PURPOSE_EMAIL: u32 = 6;
const IBUS_PURPOSE_PASSWORD: u32 = 8;
const IBUS_PURPOSE_PIN: u32 = 9;
const IBUS_HINT_PRIVATE: u32 = 1 << 11;

pub struct IBusEngineState {
    pub session: InputSession,
    pub config_mgr: ConfigManager,
    pub layout_mgr: LayoutManager,
    pub mapper: KeycodeMapper,
    pub alt_gr: bool,
    pub active_layout_name: String,
    pub commit_count: usize,
    pub is_sensitive_field: bool,
    pub is_private_field: bool,
    pub client_caps: u32,
    pub content_type: (u32, u32),
}

impl IBusEngineState {
    pub fn reload_if_changed(&mut self) {
        if self.config_mgr.check_and_reload() {
            let cfg = self.config_mgr.config.clone();
            cfg.apply_to_session(&mut self.session);
            let user_ac = self.config_mgr.get_user_autocorrect_path();
            self.session.load_user_autocorrect(&user_ac);
            let user_learned = self.config_mgr.get_user_learned_path();
            if user_learned.exists() {
                self.session.load_user_learned(&user_learned);
            }

            let new_layout = self.config_mgr.config.general.active_layout.clone();
            if new_layout != self.active_layout_name {
                let system_dir = ConfigManager::get_system_layout_dir();
                let user_dir = self.config_mgr.get_user_layout_dir();
                self.layout_mgr.discover_layouts(system_dir, user_dir);
                self.apply_layout(&new_layout);
                let cfg = self.config_mgr.config.clone();
                cfg.apply_to_session(&mut self.session);
                self.session.reset();
            }
        }
    }

    pub fn apply_layout(&mut self, layout_name: &str) {
        self.active_layout_name = layout_name.to_string();
        if let Some(json) = self.layout_mgr.load_layout_json(layout_name) {
            let layout_type = if self
                .layout_mgr
                .get_layout(layout_name)
                .map(|i| i.layout_type.as_str())
                == Some("fixed")
            {
                ActiveLayoutType::Fixed
            } else {
                ActiveLayoutType::Phonetic
            };
            self.session.set_layout(layout_type, &json);
        }
    }

    pub fn commit(&mut self, idx: usize) -> Option<String> {
        let committed = if !self.is_private_field && !self.is_sensitive_field {
            lekhani_settings::commit_with_bigram_memory(&mut self.session, idx)?
        } else {
            self.session.commit(idx)?
        };
        if !self.is_private_field && !self.is_sensitive_field {
            self.commit_count += 1;
            if self.commit_count.is_multiple_of(5) {
                lekhani_settings::flush_learned_async(&self.session, &self.config_mgr);
            }
        }
        Some(committed)
    }
}

pub struct LekhaniIBusEngine {
    pub state: Arc<Mutex<IBusEngineState>>,
}

impl LekhaniIBusEngine {
    pub fn new_for_engine(engine_name: &str) -> Self {
        let config_mgr = ConfigManager::new();
        let mut layout_mgr = LayoutManager::new();

        let system_dir = ConfigManager::get_system_layout_dir();
        let user_dir = config_mgr.get_user_layout_dir();
        layout_mgr.discover_layouts(system_dir, user_dir);

        let mut session = InputSession::new();
        let system_data = ConfigManager::get_system_data_dir();
        let user_ac = config_mgr.get_user_autocorrect_path();
        let user_learned = config_mgr.get_user_learned_path();
        lekhani_settings::load_session_database(&mut session, &system_data);
        session.load_user_autocorrect(&user_ac);
        session.load_user_learned(&user_learned);
        lekhani_settings::load_bigram_memory(&config_mgr);
        // Keep per-process stats starting at 0 so delta-merge flush never doubles on-disk totals.
        config_mgr.config.apply_to_session(&mut session);

        // Prefer layout mapped from IBus engine name (e.g. lekhani-avro), else config default.
        let active_name = map_engine_name_to_layout(engine_name)
            .map(str::to_string)
            .unwrap_or_else(|| config_mgr.config.general.active_layout.clone());
        if let Some(json) = layout_mgr.load_layout_json(&active_name) {
            let layout_type = if layout_mgr
                .get_layout(&active_name)
                .map(|i| i.layout_type.as_str())
                == Some("fixed")
            {
                ActiveLayoutType::Fixed
            } else {
                ActiveLayoutType::Phonetic
            };
            session.set_layout(layout_type, &json);
        }

        let state = IBusEngineState {
            session,
            config_mgr,
            layout_mgr,
            mapper: KeycodeMapper::new(),
            alt_gr: false,
            active_layout_name: active_name,
            commit_count: 0,
            is_sensitive_field: false,
            is_private_field: false,
            client_caps: 0,
            content_type: (0, 0),
        };

        Self {
            state: Arc::new(Mutex::new(state)),
        }
    }

    pub fn service(&self) -> LekhaniIBusService {
        LekhaniIBusService {
            state: Arc::clone(&self.state),
        }
    }
}

pub struct LekhaniIBusService {
    pub state: Arc<Mutex<IBusEngineState>>,
}

#[interface(name = "org.freedesktop.IBus.Service")]
impl LekhaniIBusService {
    async fn destroy(
        &mut self,
        #[zbus(object_server)] server: &zbus::ObjectServer,
        #[zbus(signal_context)] emitter: zbus::object_server::SignalContext<'_>,
    ) -> zbus::fdo::Result<()> {
        debug!("IBus Service Destroy");
        let mut st = self.state.lock().await;
        lekhani_settings::flush_learned_async(&st.session, &st.config_mgr);
        st.session.reset();
        drop(st);
        let path = emitter.path().to_owned();
        let _ = server.remove::<LekhaniIBusEngine, _>(&path).await;
        let _ = server.remove::<Self, _>(&path).await;
        Ok(())
    }
}

async fn emit_commit_text(emitter: &zbus::object_server::SignalContext<'_>, text: &str) {
    let _ = LekhaniIBusEngine::commit_text(emitter, ibus_text(text)).await;
}

async fn emit_update_preedit_text(
    emitter: &zbus::object_server::SignalContext<'_>,
    text: &str,
    cursor_pos: u32,
    visible: bool,
) {
    let mode = if visible {
        IBUS_ENGINE_PREEDIT_COMMIT
    } else {
        IBUS_ENGINE_PREEDIT_CLEAR
    };
    let _ =
        LekhaniIBusEngine::update_preedit_text(emitter, ibus_text(text), cursor_pos, visible, mode)
            .await;
}

async fn emit_hide_preedit_text(emitter: &zbus::object_server::SignalContext<'_>) {
    emit_update_preedit_text(emitter, "", 0, false).await;
}

async fn emit_update_lookup_table(
    emitter: &zbus::object_server::SignalContext<'_>,
    candidates: &[String],
    selected_index: u32,
    visible: bool,
) {
    let table = ibus_lookup_table(candidates, selected_index, IBUS_LOOKUP_PAGE_SIZE, visible);
    let _ = LekhaniIBusEngine::update_lookup_table(emitter, table, visible).await;
}

async fn emit_hide_lookup_table(emitter: &zbus::object_server::SignalContext<'_>) {
    emit_update_lookup_table(emitter, &[], 0, false).await;
}

async fn emit_update_auxiliary_text(
    emitter: &zbus::object_server::SignalContext<'_>,
    text: &str,
    visible: bool,
) {
    let _ = LekhaniIBusEngine::update_auxiliary_text(emitter, ibus_text(text), visible).await;
}

async fn emit_hide_auxiliary_text(emitter: &zbus::object_server::SignalContext<'_>) {
    emit_update_auxiliary_text(emitter, "", false).await;
}

async fn sync_ibus_lookup_and_aux(
    emitter: &zbus::object_server::SignalContext<'_>,
    show_candidates: bool,
    cands: &[String],
    sel: u32,
    aux: Option<&str>,
) {
    if show_candidates && !cands.is_empty() {
        emit_update_lookup_table(emitter, cands, sel, true).await;
        if let Some(a) = aux.filter(|s| !s.is_empty()) {
            emit_update_auxiliary_text(emitter, a, true).await;
        } else {
            emit_hide_auxiliary_text(emitter).await;
        }
    } else {
        emit_hide_lookup_table(emitter).await;
        emit_hide_auxiliary_text(emitter).await;
    }
}

#[interface(name = "org.freedesktop.IBus.Engine")]
impl LekhaniIBusEngine {
    #[zbus(signal)]
    async fn commit_text(
        emitter: &zbus::object_server::SignalContext<'_>,
        text: Value<'_>,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn update_preedit_text(
        emitter: &zbus::object_server::SignalContext<'_>,
        text: Value<'_>,
        cursor_pos: u32,
        visible: bool,
        mode: u32,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn update_lookup_table(
        emitter: &zbus::object_server::SignalContext<'_>,
        table: Value<'_>,
        visible: bool,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn update_auxiliary_text(
        emitter: &zbus::object_server::SignalContext<'_>,
        text: Value<'_>,
        visible: bool,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn register_properties(
        emitter: &zbus::object_server::SignalContext<'_>,
        prop_list: Value<'_>,
    ) -> zbus::Result<()>;

    async fn process_key_event(
        &mut self,
        #[zbus(signal_context)] emitter: zbus::object_server::SignalContext<'_>,
        keyval: u32,
        _keycode: u32,
        state_mask: u32,
    ) -> zbus::fdo::Result<bool> {
        let mut st = self.state.lock().await;

        // Check key release
        if (state_mask & IBUS_RELEASE_MASK) != 0 {
            if keyval == IBUS_KEY_ALT_R || keyval == IBUS_KEY_ISO_LEVEL3_SHIFT {
                st.alt_gr = false;
            }
            return Ok(false);
        }

        // Standalone modifier keys (Shift_L, Shift_R, Ctrl, Alt, Super, AltGr, CapsLock)
        // must NOT commit active preedit or dismiss the candidate window.
        if matches!(keyval, 0xffe1..=0xffee | 0xfe03 | 0xfe08 | 0xfe09) {
            if keyval == IBUS_KEY_ALT_R || keyval == IBUS_KEY_ISO_LEVEL3_SHIFT {
                st.alt_gr = true;
            }
            return Ok(false);
        }

        // Auto-sync configuration, autocorrect, and layout if modified externally
        st.reload_if_changed();

        // Bypass transliteration completely inside password, PIN, URL, or email fields
        if st.is_sensitive_field {
            if st.session.is_active() {
                st.session.reset();
                emit_hide_preedit_text(&emitter).await;
                sync_ibus_lookup_and_aux(&emitter, false, &[], 0, None).await;
            }
            return Ok(false);
        }

        // Pass modifier hotkeys (Ctrl+C, Ctrl+V, Alt+Tab, Super/Meta shortcuts, etc.) through to app
        let is_ctrl = (state_mask & (1 << 2)) != 0;
        let is_alt = (state_mask & (1 << 3)) != 0;
        let is_super = (state_mask & ((1 << 26) | (1 << 28))) != 0;

        if is_super {
            if st.session.is_active() {
                let idx = st.session.get_selected_index();
                if let Some(committed) = st.commit(idx) {
                    emit_commit_text(&emitter, &committed).await;
                }
                emit_hide_preedit_text(&emitter).await;
                sync_ibus_lookup_and_aux(&emitter, false, &[], 0, None).await;
            }
            return Ok(false);
        }

        // Alt+1 / Alt+2 applies the active LPS letter chip in-flight (opt-in)
        if st.config_mgr.config.phonetic.enable_lps_chip_shortcut
            && is_alt
            && !is_ctrl
            && !st.alt_gr
            && (keyval == IBUS_KEY_1 || keyval == IBUS_KEY_1 + 1)
        {
            let alt_idx = if keyval == IBUS_KEY_1 { 0 } else { 1 };
            if st.session.apply_lps_chip(alt_idx) {
                let preedit = st.session.get_preedit_text();
                let cands = {
                    if !st.is_private_field && !st.is_sensitive_field {
                        lekhani_settings::boost_session_bigram_memory(&mut st.session);
                    }
                    st.session.get_candidates()
                };
                let aux = st.session.get_auxiliary_text();
                let show_cands = st.config_mgr.config.ui.show_candidates;
                emit_update_preedit_text(&emitter, &preedit, preedit.chars().count() as u32, true)
                    .await;
                sync_ibus_lookup_and_aux(&emitter, show_cands, cands, 0, Some(&aux)).await;
                return Ok(true);
            }
        }

        // Direct Selection via 1..5 in Prediction Mode (only without Ctrl or Alt)
        if st.config_mgr.config.ui.show_candidates
            && !is_ctrl
            && !(is_alt && !st.alt_gr)
            && st.session.is_prediction_mode()
        {
            let cand_idx = if (IBUS_KEY_1..=IBUS_KEY_5).contains(&keyval) {
                Some((keyval - IBUS_KEY_1) as usize)
            } else if (IBUS_KEY_KP_1..=IBUS_KEY_KP_5).contains(&keyval) {
                Some((keyval - IBUS_KEY_KP_1) as usize)
            } else {
                None
            };

            if let Some(idx) = cand_idx {
                if idx < st.session.get_candidates().len() {
                    if let Some(committed) = st.commit(idx) {
                        emit_commit_text(&emitter, &committed).await;
                        if st.config_mgr.config.ui.show_candidates
                            && st.config_mgr.config.phonetic.enable_predictive_next_words
                        {
                            st.session.populate_predictions();
                            let cands = {
                                if !st.is_private_field && !st.is_sensitive_field {
                                    lekhani_settings::boost_session_bigram_memory(&mut st.session);
                                }
                                st.session.get_candidates()
                            };
                            sync_ibus_lookup_and_aux(&emitter, true, cands, 0, None).await;
                        } else {
                            sync_ibus_lookup_and_aux(&emitter, false, &[], 0, None).await;
                            emit_hide_preedit_text(&emitter).await;
                        }
                        return Ok(true);
                    }
                }
            }
        }

        // Special handling for navigation and triggers
        match keyval {
            IBUS_KEY_BACKSPACE => {
                let handled = st.session.process_backspace();
                if st.session.is_active() {
                    let preedit = st.session.get_preedit_text();
                    let cands = {
                        if !st.is_private_field && !st.is_sensitive_field {
                            lekhani_settings::boost_session_bigram_memory(&mut st.session);
                        }
                        st.session.get_candidates()
                    };
                    let sel = st.session.get_selected_index() as u32;
                    let show_cands = st.config_mgr.config.ui.show_candidates;
                    emit_update_preedit_text(
                        &emitter,
                        &preedit,
                        preedit.chars().count() as u32,
                        true,
                    )
                    .await;
                    sync_ibus_lookup_and_aux(&emitter, show_cands, cands, sel, None).await;
                    return Ok(handled);
                } else {
                    emit_hide_preedit_text(&emitter).await;
                    sync_ibus_lookup_and_aux(&emitter, false, &[], 0, None).await;
                    return Ok(handled);
                }
            }
            IBUS_KEY_ESCAPE => {
                if st.session.is_active() || st.session.is_prediction_mode() {
                    st.session.reset();
                    emit_hide_preedit_text(&emitter).await;
                    sync_ibus_lookup_and_aux(&emitter, false, &[], 0, None).await;
                    return Ok(true);
                }
                return Ok(false);
            }
            IBUS_KEY_RETURN => {
                if st.session.is_prediction_mode() {
                    if st.session.is_prediction_navigated() {
                        let idx = st.session.get_selected_index();
                        if let Some(committed) = st.commit(idx) {
                            emit_commit_text(&emitter, &committed).await;
                            if st.config_mgr.config.ui.show_candidates
                                && st.config_mgr.config.phonetic.enable_predictive_next_words
                            {
                                st.session.populate_predictions();
                                let cands = {
                                    if !st.is_private_field && !st.is_sensitive_field {
                                        lekhani_settings::boost_session_bigram_memory(
                                            &mut st.session,
                                        );
                                    }
                                    st.session.get_candidates()
                                };
                                sync_ibus_lookup_and_aux(&emitter, true, cands, 0, None).await;
                            } else {
                                sync_ibus_lookup_and_aux(&emitter, false, &[], 0, None).await;
                                emit_hide_preedit_text(&emitter).await;
                            }
                        }
                        return Ok(true);
                    } else {
                        st.session.reset();
                        emit_hide_preedit_text(&emitter).await;
                        sync_ibus_lookup_and_aux(&emitter, false, &[], 0, None).await;
                        return Ok(false);
                    }
                }
                if st.session.is_active() {
                    let idx = st.session.get_selected_index();
                    if let Some(committed) = st.commit(idx) {
                        emit_commit_text(&emitter, &committed).await;
                        if st.config_mgr.config.ui.show_candidates
                            && st.config_mgr.config.phonetic.enable_predictive_next_words
                        {
                            st.session.populate_predictions();
                            let cands = {
                                if !st.is_private_field && !st.is_sensitive_field {
                                    lekhani_settings::boost_session_bigram_memory(&mut st.session);
                                }
                                st.session.get_candidates()
                            };
                            sync_ibus_lookup_and_aux(&emitter, true, cands, 0, None).await;
                        } else {
                            sync_ibus_lookup_and_aux(&emitter, false, &[], 0, None).await;
                            emit_hide_preedit_text(&emitter).await;
                        }
                    }
                    return Ok(st
                        .config_mgr
                        .config
                        .phonetic
                        .enter_key_closes_candidate_window);
                }
                return Ok(false);
            }
            IBUS_KEY_SPACE | IBUS_KEY_KP_ENTER => {
                if st.session.is_prediction_mode() {
                    if st.session.is_prediction_navigated() {
                        let idx = st.session.get_selected_index();
                        if let Some(committed) = st.commit(idx) {
                            emit_commit_text(&emitter, &committed).await;
                            if st.config_mgr.config.ui.show_candidates
                                && st.config_mgr.config.phonetic.enable_predictive_next_words
                            {
                                st.session.populate_predictions();
                                let cands = {
                                    if !st.is_private_field && !st.is_sensitive_field {
                                        lekhani_settings::boost_session_bigram_memory(
                                            &mut st.session,
                                        );
                                    }
                                    st.session.get_candidates()
                                };
                                sync_ibus_lookup_and_aux(&emitter, true, cands, 0, None).await;
                            } else {
                                sync_ibus_lookup_and_aux(&emitter, false, &[], 0, None).await;
                                emit_hide_preedit_text(&emitter).await;
                            }
                        }
                        return Ok(true);
                    } else {
                        st.session.reset();
                        emit_hide_preedit_text(&emitter).await;
                        sync_ibus_lookup_and_aux(&emitter, false, &[], 0, None).await;
                        return Ok(false);
                    }
                }
                if st.session.is_active() {
                    let idx = st.session.get_selected_index();
                    if let Some(committed) = st.commit(idx) {
                        emit_commit_text(&emitter, &committed).await;
                        if st.config_mgr.config.ui.show_candidates
                            && st.config_mgr.config.phonetic.enable_predictive_next_words
                        {
                            st.session.populate_predictions();
                            let cands = {
                                if !st.is_private_field && !st.is_sensitive_field {
                                    lekhani_settings::boost_session_bigram_memory(&mut st.session);
                                }
                                st.session.get_candidates()
                            };
                            sync_ibus_lookup_and_aux(&emitter, true, cands, 0, None).await;
                        } else {
                            sync_ibus_lookup_and_aux(&emitter, false, &[], 0, None).await;
                            emit_hide_preedit_text(&emitter).await;
                        }
                    }
                }
                return Ok(false);
            }
            IBUS_KEY_RIGHT | IBUS_KEY_LEFT => {
                if st.session.is_active() {
                    let sel = st.session.get_selected_index();
                    if let Some(committed) = st.commit(sel) {
                        emit_commit_text(&emitter, &committed).await;
                        sync_ibus_lookup_and_aux(&emitter, false, &[], 0, None).await;
                        emit_hide_preedit_text(&emitter).await;
                        st.session.clear_context();
                    }
                } else if st.session.is_prediction_mode() {
                    st.session.reset();
                    sync_ibus_lookup_and_aux(&emitter, false, &[], 0, None).await;
                }
                return Ok(false);
            }
            IBUS_KEY_DOWN => {
                if st.config_mgr.config.ui.show_candidates
                    && (st.session.is_active() || st.session.is_prediction_mode())
                {
                    st.session.select_next();
                    let cands = {
                        if !st.is_private_field && !st.is_sensitive_field {
                            lekhani_settings::boost_session_bigram_memory(&mut st.session);
                        }
                        st.session.get_candidates()
                    };
                    let sel = st.session.get_selected_index() as u32;
                    sync_ibus_lookup_and_aux(&emitter, true, cands, sel, None).await;
                    return Ok(true);
                }
                return Ok(false);
            }
            IBUS_KEY_UP => {
                if st.config_mgr.config.ui.show_candidates
                    && (st.session.is_active() || st.session.is_prediction_mode())
                {
                    st.session.select_prev();
                    let cands = {
                        if !st.is_private_field && !st.is_sensitive_field {
                            lekhani_settings::boost_session_bigram_memory(&mut st.session);
                        }
                        st.session.get_candidates()
                    };
                    let sel = st.session.get_selected_index() as u32;
                    sync_ibus_lookup_and_aux(&emitter, true, cands, sel, None).await;
                    return Ok(true);
                }
                return Ok(false);
            }
            IBUS_KEY_TAB => {
                if st.config_mgr.config.ui.show_candidates
                    && (st.session.is_active() || st.session.is_prediction_mode())
                {
                    let is_shift = (state_mask & 1) != 0;
                    if is_shift {
                        st.session.select_prev();
                    } else {
                        st.session.select_next();
                    }
                    let cands = {
                        if !st.is_private_field && !st.is_sensitive_field {
                            lekhani_settings::boost_session_bigram_memory(&mut st.session);
                        }
                        st.session.get_candidates()
                    };
                    let sel = st.session.get_selected_index() as u32;
                    sync_ibus_lookup_and_aux(&emitter, true, cands, sel, None).await;
                    return Ok(true);
                }
                return Ok(false);
            }
            IBUS_KEY_ALT_R | IBUS_KEY_ISO_LEVEL3_SHIFT => {
                st.alt_gr = true;
                return Ok(st.session.is_active());
            }
            _ => {}
        }

        if is_ctrl || (is_alt && !st.alt_gr) {
            if st.session.is_active() {
                let idx = st.session.get_selected_index();
                if let Some(committed) = st.commit(idx) {
                    emit_commit_text(&emitter, &committed).await;
                }
                emit_hide_preedit_text(&emitter).await;
                emit_hide_lookup_table(&emitter).await;
            }
            return Ok(false);
        }

        let mut mod_mask = 0u8;
        if (state_mask & (1 << 0)) != 0 {
            // Shift
            mod_mask |= MODIFIER_SHIFT;
        }
        if st.alt_gr || ((state_mask & (1 << 2)) != 0 && (state_mask & (1 << 3)) != 0) {
            mod_mask |= MODIFIER_ALT_GR;
        }

        let vc = st.mapper.map_keyval(keyval);
        if vc == VC_UNKNOWN {
            if st.session.is_active() {
                let idx = st.session.get_selected_index();
                if let Some(committed) = st.commit(idx) {
                    emit_commit_text(&emitter, &committed).await;
                    if st.config_mgr.config.ui.show_candidates
                        && st.config_mgr.config.phonetic.enable_predictive_next_words
                    {
                        st.session.populate_predictions();
                        let cands = {
                            if !st.is_private_field && !st.is_sensitive_field {
                                lekhani_settings::boost_session_bigram_memory(&mut st.session);
                            }
                            st.session.get_candidates()
                        };
                        sync_ibus_lookup_and_aux(&emitter, true, cands, 0, None).await;
                    } else {
                        sync_ibus_lookup_and_aux(&emitter, false, &[], 0, None).await;
                        emit_hide_preedit_text(&emitter).await;
                    }
                }
            }
            return Ok(false);
        }

        let handled = st.session.process_key(vc, mod_mask);

        // Update preedit and lookup table signals
        if st.session.is_active() {
            let preedit = st.session.get_preedit_text();
            let cands = st.session.get_candidates();
            let sel = st.session.get_selected_index() as u32;
            let show_cands = st.config_mgr.config.ui.show_candidates;
            let aux = st.session.get_auxiliary_text();
            emit_update_preedit_text(&emitter, &preedit, preedit.chars().count() as u32, true)
                .await;
            sync_ibus_lookup_and_aux(&emitter, show_cands, cands, sel, Some(&aux)).await;
        } else {
            emit_hide_preedit_text(&emitter).await;
            sync_ibus_lookup_and_aux(&emitter, false, &[], 0, None).await;
        }

        Ok(handled)
    }

    async fn focus_in(
        &mut self,
        #[zbus(signal_context)] emitter: zbus::object_server::SignalContext<'_>,
    ) -> zbus::fdo::Result<()> {
        debug!("IBus Engine Focus In");
        let prop_list = {
            let mut st = self.state.lock().await;
            st.reload_if_changed();
            let active = &st.active_layout_name;
            let classic = st.config_mgr.config.effective_classic_mode(active);
            build_prop_list(active, classic)
        };
        let _ = Self::register_properties(&emitter, prop_list).await;
        Ok(())
    }

    async fn focus_out(
        &mut self,
        #[zbus(signal_context)] emitter: zbus::object_server::SignalContext<'_>,
    ) -> zbus::fdo::Result<()> {
        debug!("IBus Engine Focus Out");
        let mut st = self.state.lock().await;
        st.alt_gr = false;
        let (purpose, hints) = st.content_type;
        let sensitive = matches!(
            purpose,
            IBUS_PURPOSE_URL | IBUS_PURPOSE_EMAIL | IBUS_PURPOSE_PASSWORD | IBUS_PURPOSE_PIN
        );
        st.is_sensitive_field = sensitive;
        st.is_private_field = sensitive || (hints & IBUS_HINT_PRIVATE) != 0;
        st.session.reset();
        emit_hide_preedit_text(&emitter).await;
        emit_hide_lookup_table(&emitter).await;
        emit_hide_auxiliary_text(&emitter).await;
        Ok(())
    }

    async fn set_cursor_location(
        &mut self,
        _x: i32,
        _y: i32,
        _w: i32,
        _h: i32,
    ) -> zbus::fdo::Result<()> {
        Ok(())
    }

    #[zbus(property(emits_changed_signal = "false"))]
    async fn content_type(&self) -> (u32, u32) {
        self.state.lock().await.content_type
    }

    #[zbus(property)]
    async fn set_content_type(&mut self, content_type: (u32, u32)) {
        let (purpose, hints) = content_type;
        let sensitive = matches!(
            purpose,
            IBUS_PURPOSE_URL | IBUS_PURPOSE_EMAIL | IBUS_PURPOSE_PASSWORD | IBUS_PURPOSE_PIN
        );
        let private = sensitive || (hints & IBUS_HINT_PRIVATE) != 0;
        let mut st = self.state.lock().await;
        st.content_type = content_type;
        st.is_sensitive_field = sensitive;
        st.is_private_field = private;
        if sensitive && st.session.is_active() {
            st.session.reset();
        }
    }

    async fn set_capabilities(&mut self, caps: u32) -> zbus::fdo::Result<()> {
        let mut st = self.state.lock().await;
        st.client_caps = caps;
        Ok(())
    }

    async fn set_surrounding_text(
        &mut self,
        text: Value<'_>,
        cursor_pos: u32,
        _anchor_pos: u32,
    ) -> zbus::fdo::Result<()> {
        let mut st = self.state.lock().await;
        if st.is_sensitive_field || st.is_private_field || st.session.is_active() {
            return Ok(());
        }
        if let Some(full) = extract_ibus_text(&text) {
            let prefix: String = full.chars().take(cursor_pos as usize).collect();
            let mut words = prefix.split_whitespace().rev();
            let last = words.next().map(|s| s.to_string());
            let prev = words.next().map(|s| s.to_string());
            st.session.phonetic.last_committed_word = last;
            st.session.phonetic.last_committed_prev_word = prev;
        }
        Ok(())
    }

    async fn candidate_clicked(
        &mut self,
        #[zbus(signal_context)] emitter: zbus::object_server::SignalContext<'_>,
        index: u32,
        _button: u32,
        _state: u32,
    ) -> zbus::fdo::Result<()> {
        let mut st = self.state.lock().await;
        if st.is_sensitive_field || st.is_private_field {
            return Ok(());
        }
        if st.session.is_active() || st.session.is_prediction_mode() {
            if let Some(committed) = st.commit(index as usize) {
                emit_commit_text(&emitter, &committed).await;
                emit_hide_preedit_text(&emitter).await;
                sync_ibus_lookup_and_aux(&emitter, false, &[], 0, None).await;
            }
        }
        Ok(())
    }

    async fn cursor_up(
        &mut self,
        #[zbus(signal_context)] emitter: zbus::object_server::SignalContext<'_>,
    ) -> zbus::fdo::Result<()> {
        let mut st = self.state.lock().await;
        if st.session.is_active() || st.session.is_prediction_mode() {
            st.session.select_prev();
            let cands = st.session.get_candidates();
            let sel = st.session.get_selected_index() as u32;
            sync_ibus_lookup_and_aux(&emitter, true, cands, sel, None).await;
        }
        Ok(())
    }

    async fn cursor_down(
        &mut self,
        #[zbus(signal_context)] emitter: zbus::object_server::SignalContext<'_>,
    ) -> zbus::fdo::Result<()> {
        let mut st = self.state.lock().await;
        if st.session.is_active() || st.session.is_prediction_mode() {
            st.session.select_next();
            let cands = st.session.get_candidates();
            let sel = st.session.get_selected_index() as u32;
            sync_ibus_lookup_and_aux(&emitter, true, cands, sel, None).await;
        }
        Ok(())
    }

    async fn page_up(
        &mut self,
        #[zbus(signal_context)] emitter: zbus::object_server::SignalContext<'_>,
    ) -> zbus::fdo::Result<()> {
        let mut st = self.state.lock().await;
        if st.session.is_active() || st.session.is_prediction_mode() {
            for _ in 0..5 {
                st.session.select_prev();
            }
            let cands = st.session.get_candidates();
            let sel = st.session.get_selected_index() as u32;
            sync_ibus_lookup_and_aux(&emitter, true, cands, sel, None).await;
        }
        Ok(())
    }

    async fn page_down(
        &mut self,
        #[zbus(signal_context)] emitter: zbus::object_server::SignalContext<'_>,
    ) -> zbus::fdo::Result<()> {
        let mut st = self.state.lock().await;
        if st.session.is_active() || st.session.is_prediction_mode() {
            for _ in 0..5 {
                st.session.select_next();
            }
            let cands = st.session.get_candidates();
            let sel = st.session.get_selected_index() as u32;
            sync_ibus_lookup_and_aux(&emitter, true, cands, sel, None).await;
        }
        Ok(())
    }

    async fn reset(
        &mut self,
        #[zbus(signal_context)] emitter: zbus::object_server::SignalContext<'_>,
    ) -> zbus::fdo::Result<()> {
        debug!("IBus Engine Reset");
        let mut st = self.state.lock().await;
        st.session.reset();
        emit_hide_preedit_text(&emitter).await;
        emit_hide_lookup_table(&emitter).await;
        emit_hide_auxiliary_text(&emitter).await;
        Ok(())
    }

    async fn enable(
        &mut self,
        #[zbus(signal_context)] emitter: zbus::object_server::SignalContext<'_>,
    ) -> zbus::fdo::Result<()> {
        info!("IBus Engine Enabled");
        let prop_list = {
            let mut guard = self.state.lock().await;
            let st = &mut *guard;
            st.config_mgr.load();
            let active = st.config_mgr.config.general.active_layout.clone();
            if active != st.active_layout_name {
                st.apply_layout(&active);
            }
            st.config_mgr.config.apply_to_session(&mut st.session);
            let classic = st.config_mgr.config.effective_classic_mode(&active);
            build_prop_list(&active, classic)
        };
        let _ = Self::register_properties(&emitter, prop_list).await;
        Ok(())
    }

    async fn property_activate(
        &mut self,
        #[zbus(signal_context)] emitter: zbus::object_server::SignalContext<'_>,
        prop_name: &str,
        _prop_state: u32,
    ) -> zbus::fdo::Result<()> {
        if prop_name == "settings.open" {
            let mut cmd = std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(|dir| dir.join("lekhani-settings")))
                .filter(|path| path.is_file())
                .map(std::process::Command::new)
                .unwrap_or_else(|| std::process::Command::new("lekhani-settings"));
            if let Ok(mut child) = cmd.spawn() {
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
            }
            return Ok(());
        }
        let prop_list = {
            let mut guard = self.state.lock().await;
            let st = &mut *guard;
            let layout_opt = match prop_name {
                "layout.lps" => Some("Lekhani Phonetic (LPS)"),
                "layout.avro" => Some("Avro Phonetic"),
                "layout.probaho" => Some("Lekhani Probaho"),
                "layout.national" => Some("National (Jatiya)"),
                "layout.probhat" => Some("Probhat"),
                "layout.unijoy" => Some("UniJoy"),
                _ => None,
            };
            if let Some(layout_name) = layout_opt {
                st.config_mgr.config.general.active_layout = layout_name.to_string();
                st.apply_layout(layout_name);
                st.config_mgr.config.apply_to_session(&mut st.session);
                st.session.reset();
                st.config_mgr.save();
            } else if prop_name == "mode.classic" {
                let active = st.config_mgr.config.general.active_layout.clone();
                let next = !st.config_mgr.config.effective_classic_mode(&active);
                let global = st.config_mgr.config.global_classic_mode();
                st.config_mgr.config.set_layout_override(&active, |o| {
                    o.classic_mode = if next == global { None } else { Some(next) };
                });
                st.config_mgr.config.apply_to_session(&mut st.session);
                st.config_mgr.save();
            }
            let active = &st.config_mgr.config.general.active_layout;
            let classic = st.config_mgr.config.effective_classic_mode(active);
            build_prop_list(active, classic)
        };
        let _ = Self::register_properties(&emitter, prop_list).await;
        Ok(())
    }

    async fn disable(
        &mut self,
        #[zbus(signal_context)] emitter: zbus::object_server::SignalContext<'_>,
    ) -> zbus::fdo::Result<()> {
        info!("IBus Engine Disabled");
        let mut st = self.state.lock().await;
        lekhani_settings::flush_learned_async(&st.session, &st.config_mgr);
        st.session.reset();
        emit_hide_preedit_text(&emitter).await;
        emit_hide_lookup_table(&emitter).await;
        emit_hide_auxiliary_text(&emitter).await;
        Ok(())
    }
}

fn extract_ibus_text(value: &Value<'_>) -> Option<String> {
    if let Value::Structure(s) = value {
        let fields = s.fields();
        // IBusText struct layout: ("IBusText", a{sv} attachments, s text, IBusAttrList attrs)
        if let Some(Value::Str(text)) = fields.get(2) {
            return Some(text.to_string());
        }
    } else if let Value::Str(text) = value {
        return Some(text.to_string());
    }
    None
}

const IBUS_PROP_TYPE_NORMAL: u32 = 0;
const IBUS_PROP_TYPE_TOGGLE: u32 = 1;
const IBUS_PROP_TYPE_RADIO: u32 = 2;
const IBUS_PROP_TYPE_SEPARATOR: u32 = 3;
const IBUS_PROP_TYPE_MENU: u32 = 4;

const IBUS_PROP_STATE_UNCHECKED: u32 = 0;
const IBUS_PROP_STATE_CHECKED: u32 = 1;

pub fn ibus_text(text: &str) -> Value<'static> {
    let empty_attrs = Value::from(
        StructureBuilder::new()
            .add_field("IBusAttrList")
            .add_field(HashMap::<String, Value<'static>>::new())
            .add_field(Vec::<Value<'static>>::new())
            .build(),
    );
    Value::from(
        StructureBuilder::new()
            .add_field("IBusText")
            .add_field(HashMap::<String, Value<'static>>::new())
            .add_field(text.to_string())
            .add_field(empty_attrs)
            .build(),
    )
}

/// Serializes an `IBusLookupTable` matching IBus 1.5.35 wire signature `(sa{sv}uubbiavav)`.
pub fn ibus_lookup_table(
    candidates: &[String],
    selected_index: u32,
    page_size: u32,
    cursor_visible: bool,
) -> Value<'static> {
    let cand_values: Vec<Value<'static>> = candidates.iter().map(|c| ibus_text(c)).collect();
    let label_count = page_size.min(16) as usize;
    let label_values: Vec<Value<'static>> = (1..=label_count)
        .map(|i| ibus_text(&i.to_string()))
        .collect();
    let clamped_cursor = if candidates.is_empty() {
        0
    } else {
        selected_index.min(candidates.len().saturating_sub(1) as u32)
    };
    Value::from(
        StructureBuilder::new()
            .add_field("IBusLookupTable")
            .add_field(HashMap::<String, Value<'static>>::new())
            .add_field(page_size)
            .add_field(clamped_cursor)
            .add_field(cursor_visible)
            .add_field(true) // round
            .add_field(IBUS_ORIENTATION_SYSTEM)
            .add_field(cand_values)
            .add_field(label_values)
            .build(),
    )
}

fn ibus_prop_list(props: Vec<Value<'static>>) -> Value<'static> {
    Value::from(
        StructureBuilder::new()
            .add_field("IBusPropList")
            .add_field(HashMap::<String, Value<'static>>::new())
            .add_field(props)
            .build(),
    )
}

fn ibus_property(
    key: &str,
    prop_type: u32,
    label: &str,
    tooltip: &str,
    state: u32,
    sub_props: Vec<Value<'static>>,
    symbol: &str,
) -> Value<'static> {
    Value::from(
        StructureBuilder::new()
            .add_field("IBusProperty")
            .add_field(HashMap::<String, Value<'static>>::new())
            .add_field(key.to_string())
            .add_field(prop_type)
            .add_field(ibus_text(label))
            .add_field(String::new())
            .add_field(ibus_text(tooltip))
            .add_field(true)
            .add_field(true)
            .add_field(state)
            .add_field(ibus_prop_list(sub_props))
            .add_field(ibus_text(symbol))
            .build(),
    )
}

fn short_layout_symbol(active_layout: &str) -> &'static str {
    if active_layout.contains("LPS") {
        "LPS"
    } else if active_layout.contains("Avro") {
        "Avro"
    } else if active_layout.contains("Probaho") {
        "Probaho"
    } else if active_layout.contains("National") || active_layout.contains("Jatiya") {
        "Jatiya"
    } else if active_layout.contains("Probhat") {
        "Probhat"
    } else if active_layout.contains("UniJoy") || active_layout.contains("Unijoy") {
        "UniJoy"
    } else {
        "BN"
    }
}

pub fn build_prop_list(active_layout: &str, classic: bool) -> Value<'static> {
    let layout_items = [
        ("layout.lps", "Lekhani Phonetic (LPS)"),
        ("layout.avro", "Avro Phonetic"),
        ("layout.probaho", "Lekhani Probaho"),
        ("layout.national", "National (Jatiya)"),
        ("layout.probhat", "Probhat"),
        ("layout.unijoy", "UniJoy"),
    ];
    let sub_props: Vec<Value<'static>> = layout_items
        .iter()
        .map(|(key, name)| {
            let checked = if active_layout == *name {
                IBUS_PROP_STATE_CHECKED
            } else {
                IBUS_PROP_STATE_UNCHECKED
            };
            ibus_property(key, IBUS_PROP_TYPE_RADIO, name, name, checked, vec![], "")
        })
        .collect();

    let symbol = short_layout_symbol(active_layout);
    let layout_menu = ibus_property(
        "layout.menu",
        IBUS_PROP_TYPE_MENU,
        &format!("Layout: {symbol}"),
        "Switch Lekhani keyboard layout",
        IBUS_PROP_STATE_UNCHECKED,
        sub_props,
        symbol,
    );
    let classic_toggle = ibus_property(
        "mode.classic",
        IBUS_PROP_TYPE_TOGGLE,
        "Classic Mode (Zero AI)",
        "Use deterministic rules without AI autocorrect",
        if classic {
            IBUS_PROP_STATE_CHECKED
        } else {
            IBUS_PROP_STATE_UNCHECKED
        },
        vec![],
        "",
    );
    let sep = ibus_property(
        "sep.1",
        IBUS_PROP_TYPE_SEPARATOR,
        "",
        "",
        IBUS_PROP_STATE_UNCHECKED,
        vec![],
        "",
    );
    let settings_btn = ibus_property(
        "settings.open",
        IBUS_PROP_TYPE_NORMAL,
        "Open Lekhani Settings...",
        "Open Lekhani Desktop Settings",
        IBUS_PROP_STATE_UNCHECKED,
        vec![],
        "",
    );
    ibus_prop_list(vec![layout_menu, classic_toggle, sep, settings_btn])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ibus_text_signature() {
        let text = ibus_text("বাংলা");
        assert_eq!(text.value_signature().as_str(), "(sa{sv}sv)");
        assert_eq!(extract_ibus_text(&text).as_deref(), Some("বাংলা"));
    }

    #[test]
    fn test_ibus_lookup_table_signature() {
        let cands = vec!["আমি".to_string(), "তুমি".to_string()];
        let table = ibus_lookup_table(&cands, 1, 5, true);
        assert_eq!(table.value_signature().as_str(), "(sa{sv}uubbiavav)");
    }

    #[test]
    fn test_map_engine_name_to_layout() {
        assert_eq!(
            map_engine_name_to_layout("lekhani-avro"),
            Some("Avro Phonetic")
        );
        assert_eq!(
            map_engine_name_to_layout("lekhani-probhat"),
            Some("Probhat")
        );
        assert_eq!(
            map_engine_name_to_layout("lekhani-lps"),
            Some("Lekhani Phonetic (LPS)")
        );
        assert_eq!(map_engine_name_to_layout("lekhani"), None);
    }

    #[test]
    fn test_build_prop_list_signature() {
        let prop_list = build_prop_list("Lekhani Phonetic (LPS)", true);
        assert_eq!(prop_list.value_signature().as_str(), "(sa{sv}av)");
    }

    #[test]
    fn test_short_layout_symbol() {
        assert_eq!(short_layout_symbol("Lekhani Phonetic (LPS)"), "LPS");
        assert_eq!(short_layout_symbol("Avro Phonetic"), "Avro");
        assert_eq!(short_layout_symbol("National (Jatiya)"), "Jatiya");
        assert_eq!(short_layout_symbol("UniJoy"), "UniJoy");
    }
}

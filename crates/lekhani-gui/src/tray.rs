//! Native Linux System Tray Icon (StatusNotifierItem + DBusMenu via pure Rust zbus)

use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use zbus::connection::Builder;
use zbus::interface;
use zbus::zvariant::{ObjectPath, OwnedValue, Value};

pub enum TrayCommand {
    UpdateLayout(String),
}

#[derive(Debug, Clone)]
pub enum TrayAction {
    CycleLayout(i32),
    SelectLayout(String),
    OpenSettings,
    OpenViewer,
    ToggleMode,
    Quit,
}

pub type ToolTipData = (String, Vec<(i32, i32, Vec<u8>)>, String, String);
pub type MenuItemTuple = (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>);

const LAYOUT_OPTIONS: &[&str] = lekhani_settings::FLAGSHIP_LAYOUTS;

// Menu IDs
const ID_ROOT: i32 = 0;
const ID_TOGGLE_MODE: i32 = 1;
const ID_SEP_1: i32 = 2;
const ID_LAYOUT_BASE: i32 = 10; // 10..15
const ID_SEP_2: i32 = 20;
const ID_OPEN_VIEWER: i32 = 21;
const ID_OPEN_SETTINGS: i32 = 22;
const ID_SEP_3: i32 = 23;
const ID_QUIT: i32 = 24;

fn owned_str(s: &str) -> OwnedValue {
    Value::from(s).try_into().unwrap()
}

fn owned_bool(b: bool) -> OwnedValue {
    Value::from(b).try_into().unwrap()
}

fn owned_i32(i: i32) -> OwnedValue {
    Value::from(i).try_into().unwrap()
}

fn build_menu_item(id: i32, active_layout: &str) -> MenuItemTuple {
    let mut props: HashMap<String, OwnedValue> = HashMap::new();
    match id {
        ID_ROOT => {
            props.insert("children-display".to_string(), owned_str("submenu"));
            let mut children = Vec::new();
            for cid in [
                ID_TOGGLE_MODE,
                ID_SEP_1,
                ID_LAYOUT_BASE,
                ID_LAYOUT_BASE + 1,
                ID_LAYOUT_BASE + 2,
                ID_LAYOUT_BASE + 3,
                ID_LAYOUT_BASE + 4,
                ID_LAYOUT_BASE + 5,
                ID_SEP_2,
                ID_OPEN_VIEWER,
                ID_OPEN_SETTINGS,
                ID_SEP_3,
                ID_QUIT,
            ] {
                let child_tuple = build_menu_item(cid, active_layout);
                if let Ok(ov) = OwnedValue::try_from(Value::from(child_tuple)) {
                    children.push(ov);
                }
            }
            return (ID_ROOT, props, children);
        }
        ID_TOGGLE_MODE => {
            props.insert("label".to_string(), owned_str("Toggle Bengali / English"));
            props.insert("enabled".to_string(), owned_bool(true));
        }
        ID_SEP_1 | ID_SEP_2 | ID_SEP_3 => {
            props.insert("type".to_string(), owned_str("separator"));
        }
        id if (ID_LAYOUT_BASE..ID_LAYOUT_BASE + LAYOUT_OPTIONS.len() as i32).contains(&id) => {
            let name = LAYOUT_OPTIONS[(id - ID_LAYOUT_BASE) as usize];
            let is_active = lekhani_settings::layouts_match(name, active_layout);
            props.insert("label".to_string(), owned_str(name));
            props.insert("toggle-type".to_string(), owned_str("radio"));
            props.insert(
                "toggle-state".to_string(),
                owned_i32(if is_active { 1 } else { 0 }),
            );
            props.insert("enabled".to_string(), owned_bool(true));
        }
        ID_OPEN_VIEWER => {
            props.insert("label".to_string(), owned_str("Layout Viewer"));
            props.insert("enabled".to_string(), owned_bool(true));
        }
        ID_OPEN_SETTINGS => {
            props.insert("label".to_string(), owned_str("Settings..."));
            props.insert("enabled".to_string(), owned_bool(true));
        }
        ID_QUIT => {
            props.insert("label".to_string(), owned_str("Quit Lekhani"));
            props.insert("enabled".to_string(), owned_bool(true));
        }
        _ => {}
    }
    (id, props, Vec::new())
}

pub struct LekhaniDbusMenu {
    pub active_layout: Arc<RwLock<String>>,
    pub action_tx: tokio::sync::mpsc::UnboundedSender<TrayAction>,
    pub revision: std::sync::atomic::AtomicU32,
}

#[interface(name = "com.canonical.dbusmenu")]
impl LekhaniDbusMenu {
    #[zbus(property)]
    fn version(&self) -> u32 {
        3
    }

    #[zbus(property)]
    fn text_direction(&self) -> &str {
        "ltr"
    }

    #[zbus(property)]
    fn status(&self) -> &str {
        "normal"
    }

    #[zbus(property)]
    fn icon_theme_path(&self) -> Vec<String> {
        vec!["/usr/share/icons/hicolor".to_string()]
    }

    fn get_layout(
        &self,
        parent_id: i32,
        _recursion_depth: i32,
        _property_names: Vec<String>,
    ) -> (u32, MenuItemTuple) {
        let rev = self.revision.load(std::sync::atomic::Ordering::Relaxed);
        let layout = self
            .active_layout
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        (rev, build_menu_item(parent_id, &layout))
    }

    fn get_group_properties(
        &self,
        ids: Vec<i32>,
        _property_names: Vec<String>,
    ) -> Vec<(i32, HashMap<String, OwnedValue>)> {
        let layout = self
            .active_layout
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        ids.into_iter()
            .map(|id| {
                let (_, props, _) = build_menu_item(id, &layout);
                (id, props)
            })
            .collect()
    }

    fn get_property(&self, id: i32, name: &str) -> zbus::fdo::Result<OwnedValue> {
        let layout = self
            .active_layout
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let (_, mut props, _) = build_menu_item(id, &layout);
        props
            .remove(name)
            .ok_or_else(|| zbus::fdo::Error::InvalidArgs(format!("Unknown property: {name}")))
    }

    fn event(&self, id: i32, event_id: &str, _data: OwnedValue, _timestamp: u32) {
        if event_id != "clicked" {
            return;
        }
        match id {
            ID_TOGGLE_MODE => {
                let _ = self.action_tx.send(TrayAction::ToggleMode);
            }
            id if (ID_LAYOUT_BASE..ID_LAYOUT_BASE + LAYOUT_OPTIONS.len() as i32).contains(&id) => {
                let name = LAYOUT_OPTIONS[(id - ID_LAYOUT_BASE) as usize];
                let _ = self
                    .action_tx
                    .send(TrayAction::SelectLayout(name.to_string()));
            }
            ID_OPEN_VIEWER => {
                let _ = self.action_tx.send(TrayAction::OpenViewer);
            }
            ID_OPEN_SETTINGS => {
                let _ = self.action_tx.send(TrayAction::OpenSettings);
            }
            ID_QUIT => {
                let _ = self.action_tx.send(TrayAction::Quit);
            }
            _ => {}
        }
    }

    fn about_to_show(&self, _id: i32) -> bool {
        true
    }

    #[zbus(signal)]
    pub async fn layout_updated(
        emitter: &zbus::object_server::SignalContext<'_>,
        revision: u32,
        parent: i32,
    ) -> zbus::Result<()>;
}

pub struct LekhaniTray {
    pub active_layout: Arc<RwLock<String>>,
    pub action_tx: tokio::sync::mpsc::UnboundedSender<TrayAction>,
}

#[interface(name = "org.kde.StatusNotifierItem")]
impl LekhaniTray {
    #[zbus(property)]
    fn category(&self) -> &str {
        "ApplicationStatus"
    }

    #[zbus(property)]
    fn id(&self) -> &str {
        "lekhani-indicator"
    }

    #[zbus(property)]
    fn title(&self) -> String {
        let layout = self.active_layout.read().unwrap_or_else(|e| e.into_inner());
        format!("Lekhani ({})", *layout)
    }

    #[zbus(property)]
    fn status(&self) -> &str {
        "Active"
    }

    #[zbus(property)]
    fn icon_name(&self) -> &str {
        "lekhani"
    }

    #[zbus(property)]
    fn overlay_icon_name(&self) -> &str {
        ""
    }

    #[zbus(property)]
    fn attention_icon_name(&self) -> &str {
        ""
    }

    #[zbus(property)]
    fn icon_theme_path(&self) -> &str {
        "/usr/share/icons/hicolor"
    }

    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn menu(&self) -> ObjectPath<'_> {
        ObjectPath::from_static_str_unchecked("/MenuBar")
    }

    fn activate(&self, _x: i32, _y: i32) {
        let _ = self.action_tx.send(TrayAction::CycleLayout(1));
    }

    fn secondary_activate(&self, _x: i32, _y: i32) {
        let _ = self.action_tx.send(TrayAction::ToggleMode);
    }

    fn scroll(&self, delta: i32, _orientation: &str) {
        if delta != 0 {
            let dir = if delta > 0 { 1 } else { -1 };
            let _ = self.action_tx.send(TrayAction::CycleLayout(dir));
        }
    }

    fn context_menu(&self, _x: i32, _y: i32) {
        let _ = self.action_tx.send(TrayAction::OpenSettings);
    }

    #[allow(clippy::type_complexity)]
    #[zbus(property)]
    fn tool_tip(&self) -> ToolTipData {
        let layout = self.active_layout.read().unwrap_or_else(|e| e.into_inner());
        (
            "lekhani".to_string(),
            Vec::new(),
            "Lekhani (লেখনী)".to_string(),
            format!("Active: {}", *layout),
        )
    }

    #[zbus(signal)]
    pub async fn new_title(emitter: &zbus::object_server::SignalContext<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    pub async fn new_icon(emitter: &zbus::object_server::SignalContext<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    pub async fn new_tool_tip(emitter: &zbus::object_server::SignalContext<'_>)
        -> zbus::Result<()>;
}

#[derive(Clone)]
pub struct TrayHandle {
    pub tx: tokio::sync::mpsc::UnboundedSender<TrayCommand>,
}

impl TrayHandle {
    pub fn update_layout(&self, layout: &str) {
        let _ = self.tx.send(TrayCommand::UpdateLayout(layout.to_string()));
    }
}

pub fn spawn_tray(
    active_layout: String,
    action_tx: tokio::sync::mpsc::UnboundedSender<TrayAction>,
) -> Option<TrayHandle> {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<TrayCommand>();
    let layout_arc = Arc::new(RwLock::new(active_layout));
    let layout_for_thread = layout_arc.clone();

    std::thread::spawn(move || {
        let rt = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => rt,
            Err(e) => {
                tracing::warn!("Failed to create tokio runtime for tray: {}", e);
                return;
            }
        };

        rt.block_on(async move {
            let item = LekhaniTray {
                active_layout: layout_for_thread.clone(),
                action_tx: action_tx.clone(),
            };
            let menu = LekhaniDbusMenu {
                active_layout: layout_for_thread.clone(),
                action_tx,
                revision: std::sync::atomic::AtomicU32::new(1),
            };
            let pid = std::process::id();
            let service_name = format!("org.kde.StatusNotifierItem-{}-1", pid);

            let b = match Builder::session() {
                Ok(b) => b,
                Err(e) => {
                    tracing::warn!("Failed to connect to session DBus for tray: {}", e);
                    return;
                }
            };

            let b = match b.name(service_name.clone()) {
                Ok(b) => b,
                Err(e) => {
                    tracing::warn!("Failed to request DBus name for tray: {}", e);
                    return;
                }
            };

            let conn = match b
                .serve_at("/StatusNotifierItem", item)
                .and_then(|b| b.serve_at("/MenuBar", menu))
            {
                Ok(b) => match b.build().await {
                    Ok(c) => c,
                    Err(e) => {
                        tracing::warn!("Failed to build DBus connection for tray: {}", e);
                        return;
                    }
                },
                Err(e) => {
                    tracing::warn!("Failed to serve StatusNotifierItem/MenuBar: {}", e);
                    return;
                }
            };

            // Register with StatusNotifierWatcher if available
            let _ = conn
                .call_method(
                    Some("org.kde.StatusNotifierWatcher"),
                    "/StatusNotifierWatcher",
                    Some("org.kde.StatusNotifierWatcher"),
                    "RegisterStatusNotifierItem",
                    &service_name,
                )
                .await;

            while let Some(cmd) = rx.recv().await {
                match cmd {
                    TrayCommand::UpdateLayout(new_layout) => {
                        if let Ok(mut guard) = layout_for_thread.write() {
                            *guard = new_layout;
                        }
                        if let Ok(iface_ref) = conn
                            .object_server()
                            .interface::<_, LekhaniTray>("/StatusNotifierItem")
                            .await
                        {
                            let ctxt = iface_ref.signal_context();
                            let _ = LekhaniTray::new_title(ctxt).await;
                            let _ = LekhaniTray::new_tool_tip(ctxt).await;
                        }
                        if let Ok(menu_ref) = conn
                            .object_server()
                            .interface::<_, LekhaniDbusMenu>("/MenuBar")
                            .await
                        {
                            let rev = menu_ref
                                .get()
                                .await
                                .revision
                                .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                                + 1;
                            let ctxt = menu_ref.signal_context();
                            let _ = LekhaniDbusMenu::layout_updated(ctxt, rev, 0).await;
                        }
                    }
                }
            }
        });
    });

    Some(TrayHandle { tx })
}

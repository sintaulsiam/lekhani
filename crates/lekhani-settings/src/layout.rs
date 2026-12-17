//! Dynamic Layout Discovery and Indexer

use hashbrown::HashMap;
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct LayoutInfo {
    pub name: String,
    pub path: PathBuf,
    pub layout_type: String, // "phonetic" or "fixed"
    pub version: String,
    pub developer: String,
    pub comment: String,
}

#[derive(Debug, Clone, Default)]
pub struct LayoutManager {
    layouts: HashMap<String, LayoutInfo>,
}

pub const FLAGSHIP_LAYOUTS: &[&str] = &[
    "Lekhani Phonetic (LPS)",
    "Avro Phonetic",
    "Lekhani Probaho",
    "National (Jatiya)",
    "Probhat",
    "UniJoy",
];

impl LayoutManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Discover layouts in system and user directories
    pub fn discover_layouts<P: AsRef<Path>>(&mut self, system_dir: P, user_dir: P) {
        self.layouts.clear();
        self.scan_dir(system_dir.as_ref());
        self.scan_dir(user_dir.as_ref());
    }

    fn scan_dir(&mut self, dir: &Path) {
        if !dir.exists() || !dir.is_dir() {
            return;
        }

        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) == Some("json") {
                    if let Ok(content) = std::fs::read_to_string(&path) {
                        if let Ok(val) = serde_json::from_str::<Value>(&content) {
                            if let Some(info) = parse_layout_info(&path, &val) {
                                self.layouts.insert(info.name.clone(), info);
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn get_layout_list(&self) -> Vec<String> {
        let mut extras: Vec<String> = self.layouts.keys().cloned().collect();
        extras.sort();

        let mut ordered = Vec::with_capacity(extras.len());
        for &flagship in FLAGSHIP_LAYOUTS {
            if let Some(pos) = extras.iter().position(|name| layouts_match(name, flagship)) {
                ordered.push(extras.remove(pos));
            }
        }
        ordered.extend(extras);
        ordered
    }

    pub fn canonical_fallback_layouts() -> Vec<String> {
        FLAGSHIP_LAYOUTS.iter().map(|&s| s.to_string()).collect()
    }

    /// Get the next layout in cyclic order based on the current layout name
    pub fn get_next_layout(&self, current: &str) -> Option<String> {
        let list = self.get_layout_list();
        if list.is_empty() {
            return None;
        }
        let clean_target = normalize_layout_str(current);
        let current_idx = list
            .iter()
            .position(|name| normalize_layout_str(name) == clean_target)
            .or_else(|| {
                list.iter().position(|name| {
                    let clean = normalize_layout_str(name);
                    clean.contains(&clean_target) || clean_target.contains(&clean)
                })
            })
            .unwrap_or(0);
        let next_idx = (current_idx + 1) % list.len();
        Some(list[next_idx].clone())
    }

    pub fn get_layout(&self, name: &str) -> Option<&LayoutInfo> {
        if let Some(info) = self.layouts.get(name) {
            return Some(info);
        }

        let clean_target = normalize_layout_str(name);
        // 1. Try normalized name match
        for info in self.layouts.values() {
            if normalize_layout_str(&info.name) == clean_target {
                return Some(info);
            }
        }

        // 2. Try file stem match (e.g. avrophonetic, Probhat, National_Jatiya)
        for info in self.layouts.values() {
            if let Some(stem) = info.path.file_stem().and_then(|s| s.to_str()) {
                if normalize_layout_str(stem) == clean_target {
                    return Some(info);
                }
            }
        }

        // 3. Substring match fallback (e.g. "avro" -> "Avro Phonetic", "jatiya" -> "National (Jatiya)")
        for info in self.layouts.values() {
            let clean_info = normalize_layout_str(&info.name);
            if clean_info.contains(&clean_target) || clean_target.contains(&clean_info) {
                return Some(info);
            }
        }

        None
    }

    pub fn load_layout_json(&self, name: &str) -> Option<Value> {
        let info = self.get_layout(name)?;
        let content = std::fs::read_to_string(&info.path).ok()?;
        serde_json::from_str(&content).ok()
    }
}

fn normalize_layout_str(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

pub fn layouts_match(a: &str, b: &str) -> bool {
    if a.eq_ignore_ascii_case(b) {
        return true;
    }
    let na = normalize_layout_str(a);
    let nb = normalize_layout_str(b);
    if na.is_empty() || nb.is_empty() {
        return false;
    }
    if na == nb {
        return true;
    }
    // Known alias equivalents
    let is_probaho_a = na.contains("probaho") || a.contains("প্রবাহ") || na.contains("flow");
    let is_probaho_b = nb.contains("probaho") || b.contains("প্রবাহ") || nb.contains("flow");
    if is_probaho_a && is_probaho_b {
        return true;
    }
    let is_lps_a = na.contains("lps") || na.contains("lekhaniphonetic");
    let is_lps_b = nb.contains("lps") || nb.contains("lekhaniphonetic");
    if is_lps_a && is_lps_b {
        return true;
    }
    false
}

pub fn short_layout_label(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.contains("LPS") || trimmed.eq_ignore_ascii_case("Lekhani Phonetic") {
        "LPS".to_string()
    } else if trimmed.eq_ignore_ascii_case("Avro Phonetic") {
        "Avro".to_string()
    } else if trimmed.contains("Probaho") || trimmed.contains("প্রবাহ") || trimmed.contains("Flow")
    {
        "Probaho".to_string()
    } else if trimmed.contains("National") || trimmed.contains("Jatiya") || trimmed.contains("জাতীয়")
    {
        "National".to_string()
    } else if trimmed.contains("Probhat") || trimmed.contains("প্রভাত") {
        "Probhat".to_string()
    } else if trimmed.eq_ignore_ascii_case("unijoy") {
        "UniJoy".to_string()
    } else if trimmed.chars().count() > 13 {
        let mut s: String = trimmed.chars().take(12).collect();
        s.push('…');
        s
    } else if trimmed.is_empty() {
        "Avro".to_string()
    } else {
        trimmed.to_string()
    }
}

fn parse_layout_info(path: &Path, val: &Value) -> Option<LayoutInfo> {
    let info = val.get("info")?;
    let layout_type = info.get("type")?.as_str()?.to_string();
    let layout_obj = info.get("layout")?;
    let name = layout_obj.get("name")?.as_str()?.to_string();
    let version = layout_obj
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("1.0")
        .to_string();
    let developer = layout_obj
        .get("developer")
        .and_then(|d| d.get("name"))
        .and_then(|v| v.as_str())
        .unwrap_or("Unknown")
        .to_string();
    let comment = layout_obj
        .get("developer")
        .and_then(|d| d.get("comment"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    Some(LayoutInfo {
        name,
        path: path.to_path_buf(),
        layout_type,
        version,
        developer,
        comment,
    })
}

fn map_spec(
    layout: Option<&serde_json::Map<String, Value>>,
    mode: i32,
    spec: &[(&str, &str, &str, &str)],
) -> Vec<String> {
    spec.iter()
        .map(|(norm_k, shift_k, alt_k, def)| {
            if let Some(map) = layout {
                let get_non_empty = |key: &str| -> Option<&str> {
                    map.get(key)
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                };
                let val = match mode {
                    0 => get_non_empty(norm_k).or_else(|| get_non_empty(shift_k)),
                    1 => get_non_empty(shift_k),
                    _ => get_non_empty(alt_k).or_else(|| get_non_empty(norm_k)),
                };
                if let Some(v) = val {
                    return v.to_string();
                }
            }
            def.to_string()
        })
        .collect()
}

/// Returns the 4 visual keyboard rows `(row1, row2, row3, row4)` for `layout_name` and `mode`
/// (`0 = Normal`, `1 = Shift`, `2 = AltGr / QWERTY`).
pub fn get_layout_rows(
    layout_mgr: &LayoutManager,
    layout_name: &str,
    mode: i32,
) -> (Vec<String>, Vec<String>, Vec<String>, Vec<String>) {
    let clean = layout_name.to_lowercase();
    let is_phonetic = clean.contains("phonetic")
        || layout_mgr
            .get_layout(layout_name)
            .map(|i| i.layout_type == "phonetic")
            .unwrap_or(false);

    if is_phonetic {
        let qwerty_r1_norm = [
            "`", "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "-", "=",
        ];
        let qwerty_r1_shift = [
            "~", "!", "@", "#", "$", "%", "^", "&", "*", "(", ")", "_", "+",
        ];
        let qwerty_r2_norm = [
            "q", "w", "e", "r", "t", "y", "u", "i", "o", "p", "[", "]", "\\",
        ];
        let qwerty_r2_shift = [
            "Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P", "{", "}", "|",
        ];
        let qwerty_r3_norm = ["a", "s", "d", "f", "g", "h", "j", "k", "l", ";", "'"];
        let qwerty_r3_shift = ["A", "S", "D", "F", "G", "H", "J", "K", "L", ":", "\""];
        let qwerty_r4_norm = ["z", "x", "c", "v", "b", "n", "m", ",", ".", "/"];
        let qwerty_r4_shift = ["Z", "X", "C", "V", "B", "N", "M", "<", ">", "?"];

        if mode == 2 {
            return (
                qwerty_r1_norm.iter().map(|s| (*s).to_string()).collect(),
                qwerty_r2_norm.iter().map(|s| (*s).to_string()).collect(),
                qwerty_r3_norm.iter().map(|s| (*s).to_string()).collect(),
                qwerty_r4_norm.iter().map(|s| (*s).to_string()).collect(),
            );
        }

        let is_lps = clean.contains("lps") || clean.contains("lekhani phonetic");
        let lps = is_lps.then(lekhani_parser::lps::LpsEngine::new);
        let avro = (!is_lps).then(lekhani_parser::default_avro_parser);

        let convert_row = |keys: &[&str]| -> Vec<String> {
            keys.iter()
                .map(|&k| {
                    let mapped = if let Some(ref engine) = lps {
                        engine
                            .convert_to_strings(k)
                            .into_iter()
                            .next()
                            .unwrap_or_default()
                    } else if let Some(ref parser) = avro {
                        parser.convert(k)
                    } else {
                        String::new()
                    };
                    if mapped.is_empty() {
                        k.to_string()
                    } else {
                        mapped
                    }
                })
                .collect()
        };

        return if mode == 1 {
            (
                convert_row(&qwerty_r1_shift),
                convert_row(&qwerty_r2_shift),
                convert_row(&qwerty_r3_shift),
                convert_row(&qwerty_r4_shift),
            )
        } else {
            (
                convert_row(&qwerty_r1_norm),
                convert_row(&qwerty_r2_norm),
                convert_row(&qwerty_r3_norm),
                convert_row(&qwerty_r4_norm),
            )
        };
    }

    let json_val = layout_mgr.load_layout_json(layout_name);
    let map = json_val
        .as_ref()
        .and_then(|v| v.get("layout"))
        .and_then(|v| v.as_object());

    let r1_spec = [
        (
            "Key_Grave_Normal",
            "Key_Tilde_Normal",
            "Key_Grave_AltGr",
            "`",
        ),
        ("Key_1_Normal", "Key_Exclaim_Normal", "Key_1_AltGr", "১"),
        ("Key_2_Normal", "Key_At_Normal", "Key_2_AltGr", "২"),
        ("Key_3_Normal", "Key_Hash_Normal", "Key_3_AltGr", "৩"),
        ("Key_4_Normal", "Key_Dollar_Normal", "Key_4_AltGr", "৪"),
        ("Key_5_Normal", "Key_Percent_Normal", "Key_5_AltGr", "৫"),
        ("Key_6_Normal", "Key_Circum_Normal", "Key_6_AltGr", "৬"),
        ("Key_7_Normal", "Key_Ampersand_Normal", "Key_7_AltGr", "৭"),
        ("Key_8_Normal", "Key_Asterisk_Normal", "Key_8_AltGr", "৮"),
        ("Key_9_Normal", "Key_ParenLeft_Normal", "Key_9_AltGr", "৯"),
        ("Key_0_Normal", "Key_ParenRight_Normal", "Key_0_AltGr", "০"),
        (
            "Key_Minus_Normal",
            "Key_UnderScore_Normal",
            "Key_Minus_AltGr",
            "-",
        ),
        (
            "Key_Equals_Normal",
            "Key_Plus_Normal",
            "Key_Equals_AltGr",
            "=",
        ),
    ];

    let r2_spec = [
        ("Key_q_Normal", "Key_Q_Normal", "Key_q_AltGr", "q"),
        ("Key_w_Normal", "Key_W_Normal", "Key_w_AltGr", "w"),
        ("Key_e_Normal", "Key_E_Normal", "Key_e_AltGr", "e"),
        ("Key_r_Normal", "Key_R_Normal", "Key_r_AltGr", "r"),
        ("Key_t_Normal", "Key_T_Normal", "Key_t_AltGr", "t"),
        ("Key_y_Normal", "Key_Y_Normal", "Key_y_AltGr", "y"),
        ("Key_u_Normal", "Key_U_Normal", "Key_u_AltGr", "u"),
        ("Key_i_Normal", "Key_I_Normal", "Key_i_AltGr", "i"),
        ("Key_o_Normal", "Key_O_Normal", "Key_o_AltGr", "o"),
        ("Key_p_Normal", "Key_P_Normal", "Key_p_AltGr", "p"),
        (
            "Key_BracketLeft_Normal",
            "Key_BraceLeft_Normal",
            "Key_BracketLeft_AltGr",
            "[",
        ),
        (
            "Key_BracketRight_Normal",
            "Key_BraceRight_Normal",
            "Key_BracketRight_AltGr",
            "]",
        ),
        (
            "Key_BackSlash_Normal",
            "Key_Bar_Normal",
            "Key_BackSlash_AltGr",
            "\\",
        ),
    ];

    let r3_spec = [
        ("Key_a_Normal", "Key_A_Normal", "Key_a_AltGr", "a"),
        ("Key_s_Normal", "Key_S_Normal", "Key_s_AltGr", "s"),
        ("Key_d_Normal", "Key_D_Normal", "Key_d_AltGr", "d"),
        ("Key_f_Normal", "Key_F_Normal", "Key_f_AltGr", "f"),
        ("Key_g_Normal", "Key_G_Normal", "Key_g_AltGr", "g"),
        ("Key_h_Normal", "Key_H_Normal", "Key_h_AltGr", "h"),
        ("Key_j_Normal", "Key_J_Normal", "Key_j_AltGr", "j"),
        ("Key_k_Normal", "Key_K_Normal", "Key_k_AltGr", "k"),
        ("Key_l_Normal", "Key_L_Normal", "Key_l_AltGr", "l"),
        (
            "Key_Semicolon_Normal",
            "Key_Colon_Normal",
            "Key_Semicolon_AltGr",
            ";",
        ),
        (
            "Key_Apostrophe_Normal",
            "Key_Quote_Normal",
            "Key_Apostrophe_AltGr",
            "'",
        ),
    ];

    let r4_spec = [
        ("Key_z_Normal", "Key_Z_Normal", "Key_z_AltGr", "z"),
        ("Key_x_Normal", "Key_X_Normal", "Key_x_AltGr", "x"),
        ("Key_c_Normal", "Key_C_Normal", "Key_c_AltGr", "c"),
        ("Key_v_Normal", "Key_V_Normal", "Key_v_AltGr", "v"),
        ("Key_b_Normal", "Key_B_Normal", "Key_b_AltGr", "b"),
        ("Key_n_Normal", "Key_N_Normal", "Key_n_AltGr", "n"),
        ("Key_m_Normal", "Key_M_Normal", "Key_m_AltGr", "m"),
        (
            "Key_Comma_Normal",
            "Key_Less_Normal",
            "Key_Comma_AltGr",
            ",",
        ),
        (
            "Key_Period_Normal",
            "Key_Greater_Normal",
            "Key_Period_AltGr",
            ".",
        ),
        (
            "Key_Slash_Normal",
            "Key_Question_Normal",
            "Key_Slash_AltGr",
            "/",
        ),
    ];

    (
        map_spec(map, mode, &r1_spec),
        map_spec(map, mode, &r2_spec),
        map_spec(map, mode, &r3_spec),
        map_spec(map, mode, &r4_spec),
    )
}

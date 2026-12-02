use std::path::{Path, PathBuf};

use serde_json::Value;

const DEFAULT: &str = r#"{
  "ping_target": "1.1.1.1",
  "data_cycle_day": null,
  "claude_config_dirs": []
}
"#;

pub const PING_TARGETS: [&str; 3] = ["1.1.1.1", "8.8.8.8", "9.9.9.9"];

#[derive(Clone, PartialEq)]
pub struct Settings {
    pub ping_target: [u8; 4],
    pub cycle_day: Option<i64>,
}

fn path() -> PathBuf {
    crate::data_dir().join("settings.json")
}

pub fn load() -> Settings {
    let path = path();
    if !path.exists() {
        let _ = std::fs::write(&path, DEFAULT);
    }
    let v: Value = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let ping_target = v["ping_target"]
        .as_str()
        .and_then(|s| s.parse::<std::net::Ipv4Addr>().ok())
        .map(|a| a.octets())
        .unwrap_or([1, 1, 1, 1]);
    let cycle_day = v["data_cycle_day"].as_i64().filter(|d| (1..=28).contains(d));
    Settings { ping_target, cycle_day }
}

pub fn json_set(path: &Path, key: &str, value: Value) -> bool {
    let mut v: Value = match std::fs::read_to_string(path) {
        Ok(text) => match serde_json::from_str(&text) {
            Ok(v @ Value::Object(_)) => v,
            _ => return false,
        },
        Err(_) => Value::Object(Default::default()),
    };
    v[key] = value;
    serde_json::to_string_pretty(&v).is_ok_and(|text| std::fs::write(path, text + "\n").is_ok())
}

pub fn set(key: &str, value: Value) -> bool {
    let _ = load();
    json_set(&path(), key, value)
}

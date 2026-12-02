use serde_json::Value;

const DEFAULT: &str = r#"{
  "ping_target": "1.1.1.1",
  "data_cycle_day": null
}
"#;

pub struct Settings {
    pub ping_target: [u8; 4],
    pub cycle_day: Option<i64>,
}

pub fn load() -> Settings {
    let path = crate::data_dir().join("settings.json");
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

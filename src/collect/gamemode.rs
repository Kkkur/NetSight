use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use serde_json::{Value, json};

use super::{phone::Phone, procs};
use crate::db;

const DEFAULT_CONFIG: &str = r#"{
  "_help": "Game mode turns on while any 'games' process runs. Names are exe file names. Edit and save; NetSight reloads it.",
  "games": ["League of Legends.exe", "VALORANT-Win64-Shipping.exe", "cs2.exe", "r5apex.exe",
            "FortniteClient-Win64-Shipping.exe", "RocketLeague.exe", "Overwatch.exe", "dota2.exe"],
  "pause_apps": ["steam.exe", "EpicGamesLauncher.exe", "EpicWebHelper.exe", "Battle.net.exe", "EADesktop.exe",
                 "GalaxyClient.exe", "qbittorrent.exe", "uTorrent.exe", "BitTorrent.exe"],
  "upload_caps_kbps": {"OneDrive.exe": 1000, "Dropbox.exe": 1000, "GoogleDriveFS.exe": 1000,
                       "Discord.exe": 3000, "firefox.exe": 2000, "chrome.exe": 2000, "msedge.exe": 2000},
  "phone_block_background_data": true
}
"#;

struct Config {
    games: HashSet<String>,
    pause: HashSet<String>,
    caps: Vec<(String, u64)>,
    phone: bool,
}

pub fn config_path() -> std::path::PathBuf {
    crate::data_dir().join("gamemode.json")
}

fn load_config() -> Config {
    let path = config_path();
    if !path.exists() {
        let _ = std::fs::write(&path, DEFAULT_CONFIG);
    }
    let text = std::fs::read_to_string(&path).unwrap_or_else(|_| DEFAULT_CONFIG.into());
    let v: Value = serde_json::from_str(&text).or_else(|_| serde_json::from_str(DEFAULT_CONFIG)).unwrap_or_default();
    let set = |k: &str| v[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).map(|s| s.to_lowercase()).collect()).unwrap_or_default();
    Config {
        games: set("games"),
        pause: set("pause_apps"),
        caps: v["upload_caps_kbps"]
            .as_object()
            .map(|o| o.iter().filter_map(|(k, x)| Some((k.clone(), x.as_u64()?))).collect())
            .unwrap_or_default(),
        phone: v["phone_block_background_data"].as_bool().unwrap_or(true),
    }
}

pub fn phone_block_enabled() -> bool {
    load_config().phone
}

pub fn set_phone_block(on: bool) -> bool {
    let _ = load_config();
    super::settings::json_set(&config_path(), "phone_block_background_data", serde_json::Value::Bool(on))
}

pub fn open_config() {
    let _ = load_config();
    let _ = std::process::Command::new("notepad.exe").arg(config_path()).spawn();
}

fn powershell(script: String) {
    std::thread::spawn(move || {
        let ps = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into()))
            .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        let _ = crate::run_hidden(&ps, &["-NoProfile", "-NonInteractive", "-Command", &script]);
    });
}

const CLEAR_QOS: &str = "Get-NetQosPolicy -ErrorAction SilentlyContinue | Where-Object Name -like 'NetSight *' | Remove-NetQosPolicy -Confirm:$false";

pub struct GameMode {
    cfg: Config,
    reload_in: u32,
    admin: bool,
    active: bool,
    game: Option<String>,
    paused: Vec<(u32, String)>,
    qos_on: bool,
    phone_uids: Vec<i64>,
}

impl GameMode {
    pub fn new(conn: &Connection, admin: bool) -> Self {
        let mut gm = GameMode {
            cfg: load_config(),
            reload_in: 15,
            admin,
            active: false,
            game: None,
            paused: Vec::new(),
            qos_on: false,
            phone_uids: Vec::new(),
        };
        if let Some(list) = db::meta_get(conn, "gm_paused") {
            let names = procs::list();
            for item in list.split(',') {
                if let Some((pid, name)) = item.split_once(':') {
                    if let Ok(pid) = pid.parse::<u32>() {
                        if names.get(&pid).is_some_and(|n| n == name) {
                            procs::set_paused(pid, false);
                        }
                    }
                }
            }
            db::meta_set(conn, "gm_paused", "");
        }
        if admin && db::meta_get(conn, "gm_qos").as_deref() == Some("1") {
            powershell(CLEAR_QOS.into());
            db::meta_set(conn, "gm_qos", "0");
        }
        gm.phone_uids = db::meta_get(conn, "gm_phone_uids")
            .map(|s| s.split(',').filter_map(|u| u.parse().ok()).collect())
            .unwrap_or_default();
        gm
    }

    pub fn mode(conn: &Connection) -> String {
        db::meta_get(conn, "gm_mode").unwrap_or_else(|| "auto".into())
    }

    pub fn tick(&mut self, conn: &Connection, procs_now: &HashMap<u32, String>, phone: Option<&Phone>) {
        self.reload_in = self.reload_in.saturating_sub(1);
        if self.reload_in == 0 {
            self.cfg = load_config();
            self.reload_in = 15;
        }
        self.game = procs_now.values().find(|n| self.cfg.games.contains(&n.to_lowercase())).cloned();
        let want = match Self::mode(conn).as_str() {
            "on" => true,
            "off" => false,
            _ => self.game.is_some(),
        };

        if want {
            let me = std::process::id();
            for (&pid, name) in procs_now {
                if pid != me && self.cfg.pause.contains(&name.to_lowercase()) && !self.paused.iter().any(|(p, _)| *p == pid) {
                    if procs::set_paused(pid, true) {
                        self.paused.push((pid, name.clone()));
                    }
                }
            }
            self.paused.retain(|(pid, _)| procs_now.contains_key(pid));
            if self.admin && !self.qos_on && !self.cfg.caps.is_empty() {
                let mut script = format!("{CLEAR_QOS}; ");
                for (app, kbps) in &self.cfg.caps {
                    let app = app.replace('\'', "");
                    script += &format!(
                        "New-NetQosPolicy -Name 'NetSight {app}' -AppPathNameMatchCondition '{app}' -ThrottleRateActionBitsPerSecond {} | Out-Null; ",
                        kbps * 1000
                    );
                }
                powershell(script);
                self.qos_on = true;
            }
            if let (Some(p), true, true) = (phone, self.cfg.phone, self.phone_uids.is_empty()) {
                let already: HashSet<i64> = p.restricted_uids().into_iter().collect();
                let add: Vec<i64> = p.third_party_uids().into_iter().filter(|u| !already.contains(u)).collect();
                p.set_restricted(&add, true);
                self.phone_uids = add;
                if self.phone_uids.is_empty() {
                    self.phone_uids.push(-1);
                }
            }
        } else {
            for (pid, _) in self.paused.drain(..) {
                procs::set_paused(pid, false);
            }
            if self.qos_on {
                powershell(CLEAR_QOS.into());
                self.qos_on = false;
            }
            if let Some(p) = phone {
                if !self.phone_uids.is_empty() {
                    let uids: Vec<i64> = self.phone_uids.drain(..).filter(|&u| u >= 0).collect();
                    p.set_restricted(&uids, false);
                }
            }
        }
        if want != self.active {
            self.active = want;
        }
        let paused: Vec<String> = self.paused.iter().map(|(p, n)| format!("{p}:{n}")).collect();
        db::meta_set(conn, "gm_paused", &paused.join(","));
        db::meta_set(conn, "gm_qos", if self.qos_on { "1" } else { "0" });
        let uids: Vec<String> = self.phone_uids.iter().filter(|&&u| u >= 0).map(|u| u.to_string()).collect();
        db::meta_set(conn, "gm_phone_uids", &uids.join(","));
    }

    pub fn status(&self, conn: &Connection) -> Value {
        let mut paused: Vec<&str> = self.paused.iter().map(|(_, n)| n.as_str()).collect();
        paused.sort_unstable();
        paused.dedup();
        json!({
            "mode": Self::mode(conn),
            "active": self.active,
            "game": self.game,
            "paused_apps": paused,
            "upload_caps": if self.qos_on { self.cfg.caps.iter().map(|(a, k)| format!("{a} {k} kbps")).collect::<Vec<_>>() } else { vec![] },
            "upload_caps_need_admin": !self.admin,
            "phone_apps_blocked": self.phone_uids.iter().filter(|&&u| u >= 0).count(),
            "config_file": config_path().display().to_string(),
        })
    }
}

pub fn undo_all() {
    let Ok(conn) = db::open() else { return };
    if let Some(list) = db::meta_get(&conn, "gm_paused") {
        let names = procs::list();
        for item in list.split(',') {
            if let Some((pid, name)) = item.split_once(':') {
                if let Ok(pid) = pid.parse::<u32>() {
                    if names.get(&pid).is_some_and(|n| n == name) {
                        procs::set_paused(pid, false);
                    }
                }
            }
        }
        db::meta_set(&conn, "gm_paused", "");
    }
    if db::meta_get(&conn, "gm_qos").as_deref() == Some("1") {
        let ps = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or(r"C:\Windows".into()))
            .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        let _ = crate::run_hidden(&ps, &["-NoProfile", "-NonInteractive", "-Command", CLEAR_QOS]);
        db::meta_set(&conn, "gm_qos", "0");
    }
    let uids: Vec<i64> = db::meta_get(&conn, "gm_phone_uids")
        .map(|s| s.split(',').filter_map(|u| u.parse().ok()).collect())
        .unwrap_or_default();
    if !uids.is_empty() {
        if let Some(p) = super::phone::find_adb().as_ref().and_then(Phone::connect) {
            p.set_restricted(&uids, false);
            db::meta_set(&conn, "gm_phone_uids", "");
        }
    }
}

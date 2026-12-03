use serde_json::Value;

use super::theme::color;
use crate::{db, fmt};

pub const SPARK_LEN: usize = 90;
pub const GOOD_MS: i64 = 80;
pub const SLOW_MS: i64 = 150;

pub fn read_live() -> Option<(i64, Value)> {
    let conn = db::open().ok()?;
    let (ts, raw) = db::live_json(&conn)?;
    Some((fmt::now() - ts, serde_json::from_str(&raw).ok()?))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Quality {
    Good,
    Fair,
    Slow,
    Lost,
    Unknown,
}

impl Quality {
    pub fn of(ping: Option<i64>, loss: i64) -> Self {
        match ping {
            None => Quality::Lost,
            Some(p) if p > SLOW_MS || loss >= 20 => Quality::Slow,
            Some(p) if p > GOOD_MS => Quality::Fair,
            Some(_) => Quality::Good,
        }
    }

    pub fn of_avg(avg: Option<f64>, lost: i64, sent: i64) -> Self {
        if sent == 0 {
            return Quality::Unknown;
        }
        if lost >= sent {
            return Quality::Lost;
        }
        Self::of(avg.map(|a| a.round() as i64), lost * 100 / sent)
    }

    pub fn tone(self) -> u32 {
        match self {
            Quality::Good => color::GREEN,
            Quality::Fair => color::AMBER,
            Quality::Slow | Quality::Lost => color::RED,
            Quality::Unknown => color::IDLE,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Quality::Good => "Good",
            Quality::Fair => "Fair",
            Quality::Slow => "Slow",
            Quality::Lost => "Lost",
            Quality::Unknown => "No data",
        }
    }

    pub fn verdict(self) -> &'static str {
        match self {
            Quality::Good => "Good for games",
            Quality::Fair => "Fine, a little laggy",
            Quality::Slow => "Slow, expect lag",
            Quality::Lost => "No reply",
            Quality::Unknown => "Waiting",
        }
    }
}

pub struct Live<'a> {
    pub v: &'a Value,
    pub stale: bool,
    pub ping: Option<i64>,
    pub loss: i64,
    pub quality: Quality,
    pub status: String,
    pub status_tone: u32,
}

impl<'a> Live<'a> {
    pub fn new(live: &'a Option<(i64, Value)>, empty: &'a Value) -> Self {
        let (age, v) = match live {
            Some((age, v)) => (*age, v),
            None => (i64::MAX, empty),
        };
        let stale = age > 15;
        let ping = v["ping_ms"].as_i64();
        let loss = v["loss_pct_last_min"].as_i64().unwrap_or(0);
        let quality = if stale { Quality::Unknown } else { Quality::of(ping, loss) };
        let (status, status_tone) = if stale {
            ("Waiting for data".to_string(), color::IDLE)
        } else if v["connection"].is_null() {
            ("Offline".to_string(), color::RED)
        } else {
            match ping {
                None => ("Pings lost".to_string(), color::RED),
                Some(p) => (format!("{} · {p} ms", quality.word()), quality.tone()),
            }
        };
        Self { v, stale, ping, loss, quality, status, status_tone }
    }

    pub fn f(&self, key: &str) -> f64 {
        self.v[key].as_f64().unwrap_or(0.0)
    }

    pub fn connection(&self) -> String {
        if self.stale {
            return "No live data yet".to_string();
        }
        let parts: Vec<&str> = [self.v["connection"]["kind"].as_str(), self.v["phone"]["network"].as_str(), self.v["phone"]["carrier"].as_str()]
            .into_iter()
            .flatten()
            .filter(|s| !s.is_empty() && *s != "?")
            .collect();
        if parts.is_empty() { "Not connected".to_string() } else { parts.join(" · ") }
    }

    pub fn phone_missing(&self) -> bool {
        self.stale || self.v["phone"].is_null()
    }

    pub fn phone_hint(&self) -> &'static str {
        if self.v["adb_found"].as_bool() == Some(false) { "adb was not found on this PC" } else { "The phone is not on USB debugging" }
    }

    pub fn per_app_hint(&self) -> Option<&'static str> {
        if self.v["per_app_live"].as_bool() == Some(true) {
            None
        } else if self.v["admin"].as_bool() == Some(true) {
            Some("Live speeds per app could not start.")
        } else {
            Some("Turn on admin features in Settings to see live speeds per app.")
        }
    }

    pub fn apps_now(&self) -> (Vec<(String, f64, f64)>, f64) {
        let mut apps: Vec<(String, f64, f64)> = self.v["apps_now"]
            .as_array()
            .map(|a| a.iter().map(|x| (exe_name(&x["app"]), x["down_bps"].as_f64().unwrap_or(0.0), x["up_bps"].as_f64().unwrap_or(0.0))).collect())
            .unwrap_or_default();
        apps.sort_by(|a, b| (b.1 + b.2).total_cmp(&(a.1 + a.2)));
        let max = apps.iter().map(|a| a.1 + a.2).fold(1.0, f64::max);
        (apps, max)
    }

    pub fn signal(&self) -> Signal {
        let p = &self.v["phone"];
        let nr = p["nr"]["sinr"].as_i64();
        let lte = p["lte"]["sinr"].as_i64();
        if self.phone_missing() {
            Signal { sinr: None, band: "—" }
        } else if nr.is_some() {
            Signal { sinr: nr, band: "5G" }
        } else {
            Signal { sinr: lte, band: "4G" }
        }
    }

    pub fn game(&self) -> GameState {
        let gm = &self.v["game_mode"];
        let mode = gm["mode"].as_str().unwrap_or("auto").to_string();
        let active = gm["active"].as_bool() == Some(true);
        let (title, note, tone) = if active {
            let title = gm["game"].as_str().map_or("On".to_string(), |g| format!("On for {}", g.trim_end_matches(".exe")));
            (title, "Background apps are held back while you play.", color::GREEN)
        } else {
            match mode.as_str() {
                "off" => ("Off".to_string(), "Nothing is paused or capped.", color::IDLE),
                "on" => ("Starting".to_string(), "Turning on now.", color::AMBER),
                _ => ("Waiting for a game".to_string(), "Turns on by itself when a game starts.", color::BLUE),
            }
        };
        GameState { mode, active, title, note, tone }
    }
}

pub struct Signal {
    pub sinr: Option<i64>,
    pub band: &'static str,
}

pub struct GameState {
    pub mode: String,
    pub active: bool,
    pub title: String,
    pub note: &'static str,
    pub tone: u32,
}

pub const GAME_MODES: [&str; 3] = ["auto", "on", "off"];

pub fn game_mode_index(mode: &str) -> usize {
    GAME_MODES.iter().position(|m| *m == mode).unwrap_or(0)
}

pub fn game_mode_line(mode: &str) -> &'static str {
    match mode {
        "on" => "Stays on until you switch it off.",
        "off" => "Never pauses or caps anything. Every change is undone.",
        _ => "Turns on when a game starts and off when it closes.",
    }
}

pub fn set_game_mode(mode: &'static str) {
    if let Ok(conn) = db::open() {
        db::meta_set(&conn, "gm_mode", mode);
    }
}

pub fn sinr_tone(sinr: Option<i64>) -> u32 {
    match sinr {
        Some(s) if s >= 13 => color::GREEN,
        Some(s) if s >= 0 => color::AMBER,
        Some(_) => color::RED,
        None => color::IDLE,
    }
}

pub fn sinr_word(sinr: Option<i64>) -> &'static str {
    match sinr {
        Some(s) if s >= 13 => "Good",
        Some(s) if s >= 0 => "Fair",
        Some(_) => "Poor",
        None => "No signal data",
    }
}

pub fn sinr_share(sinr: Option<i64>) -> Option<f32> {
    sinr.map(|s| ((s as f32 + 10.0) / 40.0).clamp(0.0, 1.0))
}

pub fn exe_name(v: &Value) -> String {
    v.as_str().unwrap_or("?").trim_end_matches(".exe").to_string()
}

pub fn short_app(name: &str) -> String {
    let known = [
        ("com.android.vending", "Play Store"),
        ("com.google.android.apps.photos", "Google Photos"),
        ("com.google.android.gms", "Google Play services"),
        ("com.google.android.youtube", "YouTube"),
        ("com.facebook.katana", "Facebook"),
        ("com.facebook.orca", "Messenger"),
        ("com.instagram.android", "Instagram"),
        ("com.whatsapp", "WhatsApp"),
        ("com.zhiliaoapp.musically", "TikTok"),
        ("com.spotify.music", "Spotify"),
        ("com.android.chrome", "Chrome"),
        ("org.telegram.messenger", "Telegram"),
        ("com.discord", "Discord"),
        ("com.netflix.mediaclient", "Netflix"),
        ("com.miui.msa.global", "Xiaomi ads (msa)"),
    ];
    if let Some((_, nice)) = known.iter().find(|(pkg, _)| *pkg == name) {
        return nice.to_string();
    }
    if name.contains('.') && !name.contains(' ') { name.rsplit('.').next().unwrap_or(name).to_string() } else { name.to_string() }
}

fn top_apps(conn: &rusqlite::Connection, table: &str, since: i64, limit: usize) -> Vec<(String, i64)> {
    db::top_apps(conn, table, since, limit + 3)
        .unwrap_or_default()
        .into_iter()
        .filter(|a| !a.app.starts_with("Tethering") && a.rx + a.tx >= 50 * 1024)
        .map(|a| (short_app(&a.app), a.rx + a.tx))
        .take(limit)
        .collect()
}

#[derive(Default)]
pub struct Today {
    pub pc: i64,
    pub cell: i64,
    pub own: i64,
    pub phone_seen: bool,
    pub phone_apps: Vec<(String, i64)>,
}

pub fn read_today() -> Option<Today> {
    let conn = db::open().ok()?;
    let since = db::period_start(&conn, "today").ok()?;
    let t = db::totals(&conn, since).ok()?;
    Some(Today { pc: t.pc_rx + t.pc_tx, cell: t.mob_rx + t.mob_tx, own: t.phone_own(), phone_seen: t.phone_secs > 0.0, phone_apps: top_apps(&conn, "phone_apps", since, 5) })
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Period {
    Today,
    Week,
    Cycle,
}

impl Period {
    pub const ALL: [Period; 3] = [Period::Today, Period::Week, Period::Cycle];
    pub const LABELS: [&'static str; 3] = ["Today", "7 days", "Cycle"];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|p| *p == self).unwrap_or(0)
    }

    fn key(self) -> &'static str {
        match self {
            Period::Today => "today",
            Period::Week => "week",
            Period::Cycle => "cycle",
        }
    }
}

pub struct Bar {
    pub pc: i64,
    pub own: i64,
    pub quality: Quality,
    pub ping: Option<f64>,
    pub axis: String,
    pub name: String,
}

pub struct History {
    pub period: Period,
    pub subtitle: String,
    pub pc: i64,
    pub cell: i64,
    pub own: i64,
    pub phone_seen: bool,
    pub bars: Vec<Bar>,
    pub current: usize,
    pub slow: Vec<String>,
    pub slow_count: usize,
    pub pc_apps: Vec<(String, i64)>,
    pub phone_apps: Vec<(String, i64)>,
}

const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

struct Day {
    weekday: &'static str,
    day: u32,
    month: &'static str,
}

fn day_of(conn: &rusqlite::Connection, ts: i64) -> Day {
    let raw = db::local_text(conn, ts, "%w|%d|%m");
    let mut parts = raw.split('|').map(|p| p.parse::<usize>().unwrap_or(0));
    let (w, d, m) = (parts.next().unwrap_or(0), parts.next().unwrap_or(1), parts.next().unwrap_or(1));
    Day { weekday: WEEKDAYS[w % 7], day: d as u32, month: MONTHS[(m.max(1) - 1) % 12] }
}

fn slow_text(conn: &rusqlite::Connection, s: &db::Slow, with_day: bool) -> String {
    let time = db::local_text(conn, s.start, "%H:%M");
    let when = if with_day { format!("{} {time}", day_of(conn, s.start).weekday) } else { time };
    let mins = ((s.end - s.start + 59) / 60).max(1);
    let worst = if s.worst > 0 { format!("worst {} ms", s.worst) } else { "no reply".to_string() };
    let lost = if s.sent > 0 { s.lost * 100 / s.sent } else { 0 };
    if lost > 0 { format!("{when} · {mins} min · {worst} · {lost}% lost") } else { format!("{when} · {mins} min · {worst}") }
}

pub fn read_history(period: Period) -> Option<History> {
    let conn = db::open().ok()?;
    let since = db::period_start(&conn, period.key()).ok()?;
    let now = fmt::now();
    let t = db::totals(&conn, since).ok()?;
    let (daily, count) = match period {
        Period::Today => (false, 24),
        Period::Week => (true, 7),
        Period::Cycle => (true, db::days_in_cycle(&conn, since).clamp(28, 31) as usize),
    };
    let step = if daily { 86400 } else { 3600 };
    let current = (((now - since) / step).max(0) as usize).min(count - 1);
    let raw = db::buckets(&conn, since, daily, count).unwrap_or_default();
    let bars = raw
        .into_iter()
        .enumerate()
        .map(|(i, b)| {
            let mid = since + i as i64 * step + step / 2;
            let (axis, name) = match period {
                Period::Today => (if i % 6 == 0 { format!("{i:02}") } else { String::new() }, format!("{i:02}:00")),
                Period::Week => {
                    let d = day_of(&conn, mid);
                    (d.weekday.to_string(), format!("{} {} {}", d.weekday, d.month, d.day))
                }
                Period::Cycle => {
                    let d = day_of(&conn, mid);
                    (if i % 5 == 0 { d.day.to_string() } else { String::new() }, format!("{} {} {}", d.weekday, d.month, d.day))
                }
            };
            Bar { pc: b.pc, own: b.own, quality: Quality::of_avg(b.ping, b.lost, b.sent), ping: b.ping, axis, name }
        })
        .collect();
    let subtitle = match period {
        Period::Today => "Since midnight".to_string(),
        Period::Week => "Last 7 days".to_string(),
        Period::Cycle => {
            let start = day_of(&conn, since);
            let left = count - current;
            format!("Since {} {} · {left} {} left", start.month, start.day, if left == 1 { "day" } else { "days" })
        }
    };
    let slow_all = db::slow_periods(&conn, since, SLOW_MS).unwrap_or_default();
    let slow = slow_all.iter().rev().take(6).map(|s| slow_text(&conn, s, period != Period::Today)).collect();
    Some(History {
        period,
        subtitle,
        pc: t.pc_rx + t.pc_tx,
        cell: t.mob_rx + t.mob_tx,
        own: t.phone_own(),
        phone_seen: t.phone_secs > 0.0,
        bars,
        current,
        slow,
        slow_count: slow_all.len(),
        pc_apps: top_apps(&conn, "pc_apps", since, 6),
        phone_apps: top_apps(&conn, "phone_apps", since, 6),
    })
}

pub fn nice_ceiling(peak: f64) -> f64 {
    let kb = 1024.0;
    let unit = if peak < 1000.0 * kb { kb } else { kb * kb };
    let v = (peak / unit).max(1.0);
    let mag = 10f64.powf(v.log10().floor());
    let n = v / mag;
    let step = if n <= 1.0 {
        1.0
    } else if n <= 2.0 {
        2.0
    } else if n <= 5.0 {
        5.0
    } else {
        10.0
    };
    step * mag * unit
}

mod etw;
mod gamemode;
mod pc;
mod pcapps;
mod phone;
mod procs;
pub mod settings;

pub use gamemode::{open_config as open_game_config, phone_block_enabled, set_phone_block, undo_all as undo_game_mode};

use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::time::{Duration, Instant};

use rusqlite::params;
use serde_json::json;

use crate::{db, fmt};

const TICK: Duration = Duration::from_secs(2);
const TICKS_PER_ROW: u32 = 5;

fn lock_path() -> std::path::PathBuf {
    crate::data_dir().join("collector.lock")
}

const STOP_KEY: &str = "collector_stop";

pub fn request_stop() {
    if let Ok(conn) = db::open() {
        db::meta_set(&conn, STOP_KEY, "1");
    }
}

pub fn is_running() -> bool {
    let Ok(f) = File::options().create(true).truncate(false).write(true).open(lock_path()) else { return false };
    match f.try_lock() {
        Ok(()) => {
            let _ = f.unlock();
            false
        }
        Err(_) => true,
    }
}

#[derive(Default)]
struct Row {
    secs: f64,
    pc_rx: i64,
    pc_tx: i64,
    pings: Vec<Option<u32>>,
    gw: Vec<u32>,
    phone: bool,
    mob_rx: i64,
    mob_tx: i64,
    teth_rx: i64,
    teth_tx: i64,
}

fn avg(v: impl Iterator<Item = u32>) -> Option<i64> {
    let (s, n) = v.fold((0u64, 0u64), |(s, n), x| (s + x as u64, n + 1));
    (n > 0).then(|| (s / n) as i64)
}

pub fn run() {
    let Ok(lock) = File::options().create(true).truncate(false).write(true).open(lock_path()) else { return };
    if lock.try_lock().is_err() {
        return;
    }
    let Ok(conn) = db::open() else { return };
    db::meta_set(&conn, STOP_KEY, "");
    std::thread::spawn(pcapps::run);
    std::thread::spawn(crate::claude::auto_connect);
    let status = crate::tray::Status::default();
    let shared = status.clone();
    std::thread::spawn(move || sample_loop(conn, shared));
    crate::tray::run(status);
    drop(lock);
}

fn sample_loop(conn: rusqlite::Connection, status: crate::tray::Status) {
    let admin = crate::admin::is_elevated();
    let per_app_live = admin && etw::start();
    let mut gm = gamemode::GameMode::new(&conn, admin);
    let pinger = pc::Pinger::new();
    let mut settings = settings::load();
    let mut settings_at = Instant::now();
    if let Some(day) = settings.cycle_day {
        db::meta_set(&conn, "cycle_day", &day.to_string());
    }
    let adb = phone::find_adb();
    let mut phone: Option<phone::Phone> = None;
    let mut phone_retry = Instant::now();
    let mut phone_info_at = Instant::now();
    let mut apps_at = Instant::now();
    let mut top_now: Option<(String, f64)> = None;

    let mut prev_if: Option<(u32, u64, u64)> = None;
    let mut last = Instant::now();
    let mut row = Row::default();
    let mut ticks = 0u32;
    let mut recent_pings: VecDeque<Option<u32>> = VecDeque::new();
    let mut pruned_at = Instant::now() - Duration::from_secs(7200);
    let mut sig = phone::Signal::default();

    loop {
        let start = Instant::now();
        let dt = last.elapsed().as_secs_f64().max(0.5);
        last = start;

        if db::meta_get(&conn, STOP_KEY).is_some_and(|v| !v.is_empty()) {
            db::meta_set(&conn, STOP_KEY, "");
            gamemode::undo_all();
            std::process::exit(0);
        }
        if start >= settings_at + Duration::from_secs(30) {
            settings_at = start;
            let fresh = settings::load();
            if fresh != settings {
                if let Some(day) = fresh.cycle_day.or(phone.as_ref().and_then(|p| p.cycle_day)) {
                    db::meta_set(&conn, "cycle_day", &day.to_string());
                }
                settings = fresh;
            }
        }
        let internet = pc::ipv4(settings.ping_target);
        let ping_target = std::net::Ipv4Addr::from(settings.ping_target).to_string();

        let iface = pc::best_iface();
        let (mut pc_rx, mut pc_tx) = (0i64, 0i64);
        if let Some(i) = &iface {
            if let Some((idx, rx, tx)) = prev_if {
                if idx == i.index {
                    pc_rx = i.rx.saturating_sub(rx) as i64;
                    pc_tx = i.tx.saturating_sub(tx) as i64;
                }
            }
            prev_if = Some((i.index, i.rx, i.tx));
        }

        let ping = pinger.as_ref().and_then(|p| p.ping(internet, 1000));
        let gw = match (&pinger, iface.as_ref().and_then(|i| i.gateway)) {
            (Some(p), Some(g)) => p.ping(g, 500),
            _ => None,
        };
        recent_pings.push_back(ping);
        while recent_pings.len() > 30 {
            recent_pings.pop_front();
        }

        if phone.is_none() && start >= phone_retry {
            phone = adb.as_ref().and_then(phone::Phone::connect);
            phone_retry = start + Duration::from_secs(15);
            if let Some(day) = phone.as_ref().and_then(|p| p.cycle_day).filter(|_| settings.cycle_day.is_none()) {
                db::meta_set(&conn, "cycle_day", &day.to_string());
            }
            apps_at = start;
        }
        let mut pd = phone::Delta::default();
        if let Some(p) = phone.as_mut() {
            match p.sample() {
                Some((d, s)) => {
                    pd = d;
                    sig = s;
                }
                None => {
                    phone = None;
                    top_now = None;
                }
            }
        }
        if let Some(p) = phone.as_mut() {
            if start >= phone_info_at {
                p.refresh_info();
                phone_info_at = start + Duration::from_secs(30);
            }
            if start >= apps_at {
                let hour = fmt::now() - fmt::now() % 3600;
                let deltas = p.app_deltas();
                top_now = deltas
                    .iter()
                    .filter(|(name, _, _)| !name.starts_with("Tethering"))
                    .max_by_key(|(_, rx, tx)| rx + tx)
                    .filter(|(_, rx, tx)| rx + tx > 64 * 1024)
                    .map(|(name, rx, tx)| (name.clone(), (rx + tx) as f64 / 60.0));
                for (app, rx, tx) in deltas {
                    let _ = conn.execute(
                        "INSERT INTO phone_apps(hour, app, rx, tx) VALUES(?1,?2,?3,?4)
                         ON CONFLICT(hour, app) DO UPDATE SET rx=rx+excluded.rx, tx=tx+excluded.tx",
                        params![hour, app, rx, tx],
                    );
                }
                apps_at = start + Duration::from_secs(60);
            }
        }

        row.secs += dt;
        row.pc_rx += pc_rx;
        row.pc_tx += pc_tx;
        row.pings.push(ping);
        row.gw.extend(gw);
        if phone.is_some() {
            row.phone = true;
            row.mob_rx += pd.mob_rx;
            row.mob_tx += pd.mob_tx;
            row.teth_rx += pd.teth_rx;
            row.teth_tx += pd.teth_tx;
        }
        ticks += 1;
        if ticks >= TICKS_PER_ROW {
            let ok: Vec<u32> = row.pings.iter().flatten().copied().collect();
            let net = phone.as_ref().map(|p| net_label(&p.net, &sig));
            let _ = conn.execute(
                "INSERT OR REPLACE INTO samples VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20)",
                params![
                    fmt::now(),
                    row.secs,
                    iface.as_ref().map(|i| i.name.clone()),
                    row.pc_rx,
                    row.pc_tx,
                    avg(ok.iter().copied()),
                    ok.iter().max().map(|&v| v as i64),
                    (row.pings.len() - ok.len()) as i64,
                    row.pings.len() as i64,
                    avg(row.gw.iter().copied()),
                    row.phone as i64,
                    row.phone.then_some(row.mob_rx),
                    row.phone.then_some(row.mob_tx),
                    row.phone.then_some(row.teth_rx),
                    row.phone.then_some(row.teth_tx),
                    net,
                    sig.lte_rsrp.filter(|_| row.phone),
                    sig.lte_sinr.filter(|_| row.phone),
                    sig.nr_rsrp.filter(|_| row.phone),
                    sig.nr_sinr.filter(|_| row.phone),
                ],
            );
            row = Row::default();
            ticks = 0;
        }

        let procs_now = procs::list();
        gm.tick(&conn, &procs_now, phone.as_ref());
        let mut apps: HashMap<String, (f64, f64)> = HashMap::new();
        if per_app_live {
            for (pid, (sent, recv)) in etw::take() {
                let name = match pid {
                    0 | 4 => "System".to_string(),
                    _ => procs_now.get(&pid).cloned().unwrap_or_else(|| format!("pid {pid}")),
                };
                let e = apps.entry(name).or_default();
                e.0 += recv as f64 / dt;
                e.1 += sent as f64 / dt;
            }
        }
        let mut apps: Vec<(String, (f64, f64))> = apps.into_iter().filter(|(_, (d, u))| d + u >= 1.0).collect();
        apps.sort_by(|a, b| (b.1.0 + b.1.1).total_cmp(&(a.1.0 + a.1.1)));
        apps.truncate(15);
        let apps_json: Vec<serde_json::Value> =
            apps.iter().map(|(n, (d, u))| json!({"app": n, "down_bps": d.round(), "up_bps": u.round()})).collect();

        let lost = recent_pings.iter().filter(|p| p.is_none()).count();
        let phone_json = phone.as_ref().map(|p| {
            json!({
                "model": p.model, "carrier": p.carrier, "network": net_label(&p.net, &sig),
                "lte": {"rsrp": sig.lte_rsrp, "sinr": sig.lte_sinr},
                "nr": {"rsrp": sig.nr_rsrp, "sinr": sig.nr_sinr},
                "cell_down_bps": pd.mob_rx as f64 / dt, "cell_up_bps": pd.mob_tx as f64 / dt,
                "to_pc_bps": pd.teth_tx as f64 / dt, "from_pc_bps": pd.teth_rx as f64 / dt,
                "own_down_bps": (pd.mob_rx - pd.teth_tx).max(0) as f64 / dt,
                "own_up_bps": (pd.mob_tx - pd.teth_rx).max(0) as f64 / dt,
                "busiest_app_last_min": top_now.as_ref().map(|(n, bps)| json!({"app": n, "bps": bps})),
            })
        });
        let live = json!({
            "ts": fmt::now(),
            "connection": iface.as_ref().map(|i| json!({"adapter": i.name, "kind": i.kind})),
            "pc_down_bps": pc_rx as f64 / dt, "pc_up_bps": pc_tx as f64 / dt,
            "ping_ms": ping, "gateway_ms": gw, "ping_target": ping_target,
            "loss_pct_last_min": (lost * 100 / recent_pings.len().max(1)),
            "phone": phone_json,
            "adb_found": adb.is_some(),
            "admin": admin,
            "per_app_live": per_app_live,
            "apps_now": apps_json,
            "game_mode": gm.status(&conn),
        });
        let _ = conn.execute("INSERT OR REPLACE INTO live(id, ts, json) VALUES(1, ?1, ?2)", params![fmt::now(), live.to_string()]);
        if let Ok(mut s) = status.lock() {
            let ping_text = ping.map_or("ping lost".to_string(), |p| format!("{p} ms"));
            let sig_text = match (&phone, sig.nr_sinr.or(sig.lte_sinr)) {
                (Some(_), Some(q)) => format!(" · signal {q} dB"),
                _ => String::new(),
            };
            let gm_text = if gm.status(&conn)["active"].as_bool() == Some(true) { " · game mode" } else { "" };
            *s = format!("↓ {} · ↑ {} · {ping_text}{sig_text}{gm_text}", fmt::rate(pc_rx as f64 / dt), fmt::rate(pc_tx as f64 / dt));
        }

        if pruned_at.elapsed() > Duration::from_secs(3600) {
            db::prune(&conn);
            pruned_at = Instant::now();
        }
        if let Some(rest) = TICK.checked_sub(start.elapsed()) {
            std::thread::sleep(rest);
        }
    }
}

fn net_label(net: &str, sig: &phone::Signal) -> String {
    match (net, sig.nr_rsrp.is_some()) {
        ("LTE", true) => "5G NSA".into(),
        ("NR", _) => "5G SA".into(),
        ("LTE", false) => "4G".into(),
        ("", _) => "?".into(),
        (other, _) => other.into(),
    }
}

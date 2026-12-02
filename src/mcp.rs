use std::io::{BufRead, Write};

use rusqlite::Connection;
use serde_json::{Value, json};

use crate::{db, fmt};

pub fn run() {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
        let Some(id) = msg.get("id").cloned() else { continue };
        let method = msg["method"].as_str().unwrap_or("");
        let reply = match method {
            "initialize" => json!({"jsonrpc":"2.0","id":id,"result":{
                "protocolVersion": msg["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "netsight", "version": env!("CARGO_PKG_VERSION")},
                "instructions": "Live and historical data use of this PC and the Android phone it tethers through (USB). \
                    Start with live_status. Byte rates are bytes per second; the phone's own use excludes what it forwards to the PC."
            }}),
            "tools/list" => json!({"jsonrpc":"2.0","id":id,"result":{"tools": tools()}}),
            "tools/call" => {
                let name = msg["params"]["name"].as_str().unwrap_or("");
                let args = &msg["params"]["arguments"];
                let (text, is_error) = match call(name, args) {
                    Ok(t) => (t, false),
                    Err(e) => (e, true),
                };
                json!({"jsonrpc":"2.0","id":id,"result":{"content":[{"type":"text","text":text}],"isError":is_error}})
            }
            "ping" => json!({"jsonrpc":"2.0","id":id,"result":{}}),
            _ => json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":format!("unknown method {method}")}}),
        };
        let _ = writeln!(out, "{reply}");
        let _ = out.flush();
    }
}

fn period_prop() -> Value {
    json!({"type":"string","description":"today, week (last 7 days), cycle (phone data cycle), or hours like 6h. Default today."})
}

fn tools() -> Value {
    json!([
        {"name":"live_status","description":"Right now: PC download/upload, ping, connection, phone signal (4G/5G), phone cellular vs tether traffic, busiest phone app.",
         "inputSchema":{"type":"object","properties":{}}},
        {"name":"usage","description":"Data used in a period: PC total, phone cellular total, how much the phone forwarded to the PC, and the phone's own apps.",
         "inputSchema":{"type":"object","properties":{"period":period_prop()}}},
        {"name":"top_apps","description":"Apps that used the most data in a period, on the PC, the phone, or both.",
         "inputSchema":{"type":"object","properties":{"period":period_prop(),
            "device":{"type":"string","enum":["pc","phone","both"],"description":"Default both."},
            "limit":{"type":"integer","description":"Default 10."}}}},
        {"name":"history","description":"Time series in buckets: PC data, phone own data, ping avg/max, loss, phone 5G/4G signal.",
         "inputSchema":{"type":"object","properties":{"hours":{"type":"number","description":"How far back. Default 6."},
            "bucket_minutes":{"type":"integer","description":"Bucket size. Default picks about 24 buckets."}}}},
        {"name":"game_mode","description":"Game mode pauses download apps, caps uploads and blocks the phone's background data while a game runs. Read its state, or set mode: auto (on while a listed game runs), on, off.",
         "inputSchema":{"type":"object","properties":{"set":{"type":"string","enum":["auto","on","off"],"description":"Omit to only read."}}}},
        {"name":"slow_periods","description":"Times the connection was slow (high ping or lost pings) and what was using data then.",
         "inputSchema":{"type":"object","properties":{"hours":{"type":"number","description":"Default 24."},
            "ping_ms":{"type":"integer","description":"Ping that counts as slow. Default 150."}}}}
    ])
}

fn call(name: &str, args: &Value) -> Result<String, String> {
    let conn = db::open().map_err(|e| format!("database: {e}"))?;
    let period = args["period"].as_str().unwrap_or("today");
    let r = match name {
        "live_status" => live_status(&conn),
        "usage" => usage(&conn, period),
        "top_apps" => top_apps(&conn, period, args["device"].as_str().unwrap_or("both"), args["limit"].as_u64().unwrap_or(10) as usize),
        "history" => history(&conn, args["hours"].as_f64().unwrap_or(6.0), args["bucket_minutes"].as_i64()),
        "game_mode" => game_mode(&conn, args["set"].as_str()),
        "slow_periods" => slow_periods(&conn, args["hours"].as_f64().unwrap_or(24.0), args["ping_ms"].as_i64().unwrap_or(150)),
        _ => return Err(format!("unknown tool {name}")),
    };
    r.map_err(|e| e.to_string())
}

fn live_status(conn: &Connection) -> rusqlite::Result<String> {
    let Some((ts, raw)) = db::live_json(conn) else {
        return Ok("No data yet: the collector just started. Try again in a few seconds.".into());
    };
    let age = fmt::now() - ts;
    let v: Value = serde_json::from_str(&raw).unwrap_or_default();
    let mut s = String::new();
    if age > 15 {
        s += &format!("WARNING: last reading is {age} s old, the collector may have stopped.\n");
    }
    let f = |k: &Value| k.as_f64().unwrap_or(0.0);
    s += &format!(
        "Connection: {} ({})\nPC: down {} ({}), up {}\nPing {}: {} | to gateway/phone: {} | lost last min: {}%\n",
        v["connection"]["kind"].as_str().unwrap_or("none"),
        v["connection"]["adapter"].as_str().unwrap_or("-"),
        fmt::rate(f(&v["pc_down_bps"])),
        fmt::mbps(f(&v["pc_down_bps"])),
        fmt::rate(f(&v["pc_up_bps"])),
        v["ping_target"].as_str().unwrap_or("internet"),
        v["ping_ms"].as_i64().map(|p| format!("{p} ms")).unwrap_or("LOST".into()),
        v["gateway_ms"].as_i64().map(|p| format!("{p} ms")).unwrap_or("-".into()),
        v["loss_pct_last_min"],
    );
    if v["per_app_live"].as_bool() == Some(true) {
        s += "Apps using the network now:
";
        for a in v["apps_now"].as_array().cloned().unwrap_or_default().iter().take(10) {
            s += &format!("  {:<32} down {:>10}  up {:>10}
", a["app"].as_str().unwrap_or("?"), fmt::rate(f(&a["down_bps"])), fmt::rate(f(&a["up_bps"])));
        }
    } else {
        s += "Live per-app speeds: off (needs admin features, enabled from the tray).
";
    }
    let gm = &v["game_mode"];
    s += &format!(
        "Game mode: {} (mode {}){}
",
        if gm["active"].as_bool() == Some(true) { "ACTIVE" } else { "inactive" },
        gm["mode"].as_str().unwrap_or("auto"),
        gm["game"].as_str().map(|g| format!(", game running: {g}")).unwrap_or_default()
    );
    let p = &v["phone"];
    if p.is_null() {
        s += if v["adb_found"].as_bool() == Some(true) {
            "Phone: not connected over USB debugging.\n"
        } else {
            "Phone: adb not found.\n"
        };
    } else {
        let sig = |o: &Value| match (o["rsrp"].as_i64(), o["sinr"].as_i64()) {
            (None, None) => "-".to_string(),
            (r, q) => format!("RSRP {} dBm, SINR {} dB", r.map_or("?".into(), |v| v.to_string()), q.map_or("?".into(), |v| v.to_string())),
        };
        s += &format!(
            "Phone: {} on {} {}\n  5G: {}\n  4G: {}\n  (SINR: 20+ great, 13+ good, 0-13 fair, below 0 poor)\n",
            p["model"].as_str().unwrap_or(""),
            p["carrier"].as_str().unwrap_or(""),
            p["network"].as_str().unwrap_or(""),
            sig(&p["nr"]),
            sig(&p["lte"]),
        );
        s += &format!(
            "  Cellular: down {}, up {}\n  Forwarded to PC: {}\n  Phone's own apps: down {}, up {}\n",
            fmt::rate(f(&p["cell_down_bps"])),
            fmt::rate(f(&p["cell_up_bps"])),
            fmt::rate(f(&p["to_pc_bps"])),
            fmt::rate(f(&p["own_down_bps"])),
            fmt::rate(f(&p["own_up_bps"])),
        );
        if let Some(app) = p["busiest_app_last_min"]["app"].as_str() {
            s += &format!("  Busiest phone app (last minute): {app}, {}\n", fmt::rate(f(&p["busiest_app_last_min"]["bps"])));
        }
    }
    Ok(s)
}

fn game_mode(conn: &Connection, set: Option<&str>) -> rusqlite::Result<String> {
    let mut s = String::new();
    if let Some(mode) = set.filter(|m| ["auto", "on", "off"].contains(m)) {
        db::meta_set(conn, "gm_mode", mode);
        s += &format!("Mode set to {mode}; the collector applies it within 2 s.
");
    }
    let gm = db::live_json(conn).and_then(|(_, raw)| serde_json::from_str::<Value>(&raw).ok()).map(|v| v["game_mode"].clone()).unwrap_or_default();
    s += &serde_json::to_string_pretty(&gm).unwrap_or_default();
    Ok(s)
}

fn since_text(since: i64) -> String {
    let h = (fmt::now() - since) as f64 / 3600.0;
    if h < 48.0 { format!("last {h:.1} h") } else { format!("last {:.1} days", h / 24.0) }
}

fn usage(conn: &Connection, period: &str) -> rusqlite::Result<String> {
    let since = db::period_start(conn, period)?;
    let t = db::totals(conn, since)?;
    let mut s = format!(
        "Period: {period} ({}), recorded {:.1} h of it\nPC: {} down, {} up (total {})\n",
        since_text(since),
        t.secs / 3600.0,
        fmt::bytes(t.pc_rx),
        fmt::bytes(t.pc_tx),
        fmt::bytes(t.pc_rx + t.pc_tx),
    );
    if t.phone_secs > 0.0 {
        s += &format!(
            "Phone cellular: {} down, {} up (total {})\n  forwarded to PC: {}\n  phone's own apps: {}\n  (phone was connected {:.1} h)\n",
            fmt::bytes(t.mob_rx),
            fmt::bytes(t.mob_tx),
            fmt::bytes(t.mob_rx + t.mob_tx),
            fmt::bytes(t.teth_tx + t.teth_rx),
            fmt::bytes(t.phone_own()),
            t.phone_secs / 3600.0,
        );
    } else {
        s += "Phone: no data in this period (not connected over USB debugging).\n";
    }
    if period == "cycle" {
        s += &format!("Data cycle resets on day {} of the month.\n", db::cycle_day(conn));
    }
    Ok(s)
}

fn top_apps(conn: &Connection, period: &str, device: &str, limit: usize) -> rusqlite::Result<String> {
    let since = db::period_start(conn, period)?;
    let mut s = format!("Period: {period} ({}), rounded to whole hours\n", since_text(since));
    for (table, label) in [("pc_apps", "PC"), ("phone_apps", "Phone (cellular)")] {
        if device != "both" && !label.to_lowercase().starts_with(device) {
            continue;
        }
        let apps = db::top_apps(conn, table, since, limit.clamp(1, 50))?;
        s += &format!("\n{label}:\n");
        if apps.is_empty() {
            s += "  no data yet\n";
        }
        for a in apps {
            s += &format!("  {:<40} {:>10} down {:>10} up\n", a.app, fmt::bytes(a.rx), fmt::bytes(a.tx));
        }
    }
    Ok(s)
}

fn history(conn: &Connection, hours: f64, bucket: Option<i64>) -> rusqlite::Result<String> {
    let hours = hours.clamp(0.1, 24.0 * 62.0);
    let bucket_s = bucket.map(|m| m * 60).unwrap_or(((hours * 3600.0 / 24.0) as i64).max(60)).max(60);
    let since = fmt::now() - (hours * 3600.0) as i64;
    let mut st = conn.prepare(
        "SELECT (ts/?2)*?2 AS b, SUM(pc_rx+pc_tx), SUM(MAX(COALESCE(mob_rx,0)-COALESCE(teth_tx,0),0)+MAX(COALESCE(mob_tx,0)-COALESCE(teth_rx,0),0)),
                AVG(ping_avg), MAX(ping_max), SUM(ping_lost)*100/MAX(SUM(ping_sent),1), AVG(nr_sinr), AVG(lte_sinr)
         FROM samples WHERE ts >= ?1 GROUP BY b ORDER BY b",
    )?;
    let mut s = format!("Buckets of {} min, oldest first. Times are local.\n", bucket_s / 60);
    s += "time              PC data    phone own  ping avg/max  loss  5G SINR  4G SINR\n";
    let rows = st.query_map(rusqlite::params![since, bucket_s], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, i64>(2)?,
            r.get::<_, Option<f64>>(3)?,
            r.get::<_, Option<i64>>(4)?,
            r.get::<_, i64>(5)?,
            r.get::<_, Option<f64>>(6)?,
            r.get::<_, Option<f64>>(7)?,
        ))
    })?;
    let opt = |v: Option<f64>| v.map(|x| format!("{x:.0}")).unwrap_or("-".into());
    for row in rows {
        let (b, pc, own, pa, pm, loss, nr, lte) = row?;
        s += &format!(
            "{:<17} {:>9}  {:>9}  {:>5}/{:<6}  {:>3}%  {:>7}  {:>7}\n",
            local_time(conn, b),
            fmt::bytes(pc),
            fmt::bytes(own),
            opt(pa),
            pm.map(|v| v.to_string()).unwrap_or("-".into()),
            loss,
            opt(nr),
            opt(lte)
        );
    }
    Ok(s)
}

fn local_time(conn: &Connection, ts: i64) -> String {
    conn.query_row("SELECT strftime('%m-%d %H:%M', ?1, 'unixepoch', 'localtime')", [ts], |r| r.get(0)).unwrap_or_default()
}

fn slow_periods(conn: &Connection, hours: f64, ping_ms: i64) -> rusqlite::Result<String> {
    let since = fmt::now() - (hours.clamp(0.1, 24.0 * 62.0) * 3600.0) as i64;
    let mut st = conn.prepare(
        "SELECT ts, secs, ping_avg, ping_max, ping_lost, ping_sent, pc_rx+pc_tx,
                MAX(COALESCE(mob_rx,0)-COALESCE(teth_tx,0),0)+MAX(COALESCE(mob_tx,0)-COALESCE(teth_rx,0),0), nr_sinr, lte_sinr
         FROM samples WHERE ts >= ?1 ORDER BY ts",
    )?;
    struct Period {
        start: i64,
        end: i64,
        worst: i64,
        lost: i64,
        pc: i64,
        own: i64,
        secs: f64,
        sinr: Vec<i64>,
    }
    let mut periods: Vec<Period> = Vec::new();
    let mut open: Option<Period> = None;
    let rows = st.query_map([since], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, f64>(1)?,
            r.get::<_, Option<i64>>(2)?,
            r.get::<_, Option<i64>>(3)?,
            r.get::<_, i64>(4)?,
            r.get::<_, i64>(5)?,
            r.get::<_, i64>(6)?,
            r.get::<_, i64>(7)?,
            r.get::<_, Option<i64>>(8)?,
            r.get::<_, Option<i64>>(9)?,
        ))
    })?;
    for row in rows {
        let (ts, secs, pavg, pmax, lost, sent, pc, own, nr, lte) = row?;
        let slow = pavg.is_some_and(|p| p > ping_ms) || (sent > 0 && lost * 2 >= sent);
        if let Some(p) = &open {
            if !slow || ts - p.end > 60 {
                periods.push(open.take().unwrap());
            }
        }
        if slow {
            let p = open.get_or_insert(Period { start: ts - secs as i64, end: ts, worst: 0, lost: 0, pc: 0, own: 0, secs: 0.0, sinr: vec![] });
            p.end = ts;
            p.worst = p.worst.max(pmax.unwrap_or(0));
            p.lost += lost;
            p.pc += pc;
            p.own += own;
            p.secs += secs;
            p.sinr.extend(nr.or(lte));
        }
    }
    periods.extend(open);
    if periods.is_empty() {
        return Ok(format!("No slow periods (ping over {ping_ms} ms or half the pings lost) in the last {hours} h."));
    }
    let total: f64 = periods.iter().map(|p| p.secs).sum();
    let mut s = format!("{} slow periods in the last {hours} h, {:.0} min in total. Longest 15, oldest first:\n", periods.len(), total / 60.0);
    let mut longest: Vec<&Period> = periods.iter().collect();
    longest.sort_by(|a, b| b.secs.total_cmp(&a.secs));
    longest.truncate(15);
    longest.sort_by_key(|p| p.start);
    for p in longest {
        let secs = p.secs.max(1.0);
        let sinr = if p.sinr.is_empty() { "-".into() } else { format!("{} dB", p.sinr.iter().sum::<i64>() / p.sinr.len() as i64) };
        let top_pc: Option<String> = conn
            .query_row(
                "SELECT app FROM pc_apps WHERE bucket = ?1 - ?1 % 3600 ORDER BY rx+tx DESC LIMIT 1",
                [p.start],
                |r| r.get(0),
            )
            .ok();
        s += &format!(
            "{} for {:.0} s: worst ping {} ms, {} pings lost, PC used {}, phone own {}, signal SINR {}{}\n",
            local_time(conn, p.start),
            secs,
            p.worst,
            p.lost,
            fmt::rate(p.pc as f64 / secs),
            fmt::rate(p.own as f64 / secs),
            sinr,
            top_pc.map(|a| format!(", top PC app that hour: {a}")).unwrap_or_default(),
        );
    }
    Ok(s)
}

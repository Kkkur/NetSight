use std::collections::HashMap;

use rusqlite::{Connection, params};
use windows::Foundation::DateTime;
use windows::Networking::Connectivity::{NetworkInformation, NetworkUsageStates};

use crate::db;

const HOUR: i64 = 3600;
const BACKFILL_DAYS: i64 = 35;

fn to_datetime(unix: i64) -> DateTime {
    DateTime { UniversalTime: (unix + 11_644_473_600) * 10_000_000 }
}

fn app_name(id: &str, name: &str) -> String {
    if id.is_empty() {
        return if name.is_empty() { "Windows system services".into() } else { name.into() };
    }
    let file = id.rsplit(['\\', '/']).next().unwrap_or(id);
    let stem = file.strip_suffix(".exe").unwrap_or(file);
    let stem = if file.ends_with(".exe") { stem } else { stem.split('_').next().unwrap_or(stem) };
    match stem {
        "svchost" => "Windows services (svchost)".into(),
        _ => stem.to_string(),
    }
}

fn usage(start: i64, end: i64) -> windows::core::Result<HashMap<String, (i64, i64)>> {
    let mut apps: HashMap<String, (i64, i64)> = HashMap::new();
    let profiles = NetworkInformation::GetConnectionProfiles()?;
    for i in 0..profiles.Size()? {
        let profile = profiles.GetAt(i)?;
        let Ok(op) = profile.GetAttributedNetworkUsageAsync(to_datetime(start), to_datetime(end), NetworkUsageStates::default())
        else {
            continue;
        };
        let Ok(list) = op.join() else { continue };
        for j in 0..list.Size()? {
            let u = list.GetAt(j)?;
            let name = app_name(
                &u.AttributionId().map(|s| s.to_string()).unwrap_or_default(),
                &u.AttributionName().map(|s| s.to_string()).unwrap_or_default(),
            );
            let e = apps.entry(name).or_default();
            e.0 += u.BytesReceived().unwrap_or(0) as i64;
            e.1 += u.BytesSent().unwrap_or(0) as i64;
        }
    }
    Ok(apps)
}

fn store_hour(conn: &Connection, hour: i64, now: i64) {
    let Ok(apps) = usage(hour, (hour + HOUR).min(now)) else { return };
    let _ = conn.execute("DELETE FROM pc_apps WHERE bucket=?1", [hour]);
    for (app, (rx, tx)) in apps {
        if rx + tx > 0 {
            let _ = conn.execute("INSERT OR REPLACE INTO pc_apps(bucket, app, rx, tx) VALUES(?1,?2,?3,?4)", params![hour, app, rx, tx]);
        }
    }
}

pub fn run() {
    let Ok(conn) = db::open() else { return };
    let now = crate::fmt::now();
    let current = now - now % HOUR;
    let done: i64 = db::meta_get(&conn, "pc_apps_done").and_then(|v| v.parse().ok()).unwrap_or(current - BACKFILL_DAYS * 86400);
    let mut hour = done.max(current - BACKFILL_DAYS * 86400);
    while hour < current {
        store_hour(&conn, hour, now);
        hour += HOUR;
        db::meta_set(&conn, "pc_apps_done", &hour.to_string());
    }
    loop {
        let now = crate::fmt::now();
        let current = now - now % HOUR;
        store_hour(&conn, current - HOUR, now);
        store_hour(&conn, current, now);
        db::meta_set(&conn, "pc_apps_done", &(current - HOUR).to_string());
        std::thread::sleep(std::time::Duration::from_secs(300));
    }
}

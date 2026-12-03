use rusqlite::{Connection, OptionalExtension, params};

pub fn open() -> rusqlite::Result<Connection> {
    let conn = Connection::open(crate::data_dir().join("netsight.db"))?;
    conn.busy_timeout(std::time::Duration::from_secs(3))?;
    conn.execute_batch(
        "PRAGMA journal_mode=WAL;
         PRAGMA synchronous=NORMAL;
         CREATE TABLE IF NOT EXISTS samples(
            ts INTEGER PRIMARY KEY, secs REAL, iface TEXT,
            pc_rx INTEGER, pc_tx INTEGER,
            ping_avg INTEGER, ping_max INTEGER, ping_lost INTEGER, ping_sent INTEGER, gw_avg INTEGER,
            phone INTEGER, mob_rx INTEGER, mob_tx INTEGER, teth_rx INTEGER, teth_tx INTEGER,
            net TEXT, lte_rsrp INTEGER, lte_sinr INTEGER, nr_rsrp INTEGER, nr_sinr INTEGER);
         CREATE TABLE IF NOT EXISTS live(id INTEGER PRIMARY KEY CHECK(id=1), ts INTEGER, json TEXT);
         CREATE TABLE IF NOT EXISTS phone_apps(hour INTEGER, app TEXT, rx INTEGER, tx INTEGER, PRIMARY KEY(hour, app));
         CREATE TABLE IF NOT EXISTS pc_apps(bucket INTEGER, app TEXT, rx INTEGER, tx INTEGER, PRIMARY KEY(bucket, app));
         CREATE TABLE IF NOT EXISTS meta(k TEXT PRIMARY KEY, v TEXT);",
    )?;
    Ok(conn)
}

pub fn meta_get(conn: &Connection, key: &str) -> Option<String> {
    conn.query_row("SELECT v FROM meta WHERE k=?1", [key], |r| r.get(0)).optional().ok().flatten()
}

pub fn meta_set(conn: &Connection, key: &str, value: &str) {
    let _ = conn.execute("INSERT OR REPLACE INTO meta(k, v) VALUES(?1, ?2)", params![key, value]);
}

pub fn cycle_day(conn: &Connection) -> i64 {
    meta_get(conn, "cycle_day").and_then(|v| v.parse().ok()).unwrap_or(1).clamp(1, 28)
}

pub fn period_start(conn: &Connection, period: &str) -> rusqlite::Result<i64> {
    if let Some(h) = period.strip_suffix('h').and_then(|n| n.parse::<i64>().ok()) {
        return Ok(crate::fmt::now() - h.clamp(1, 24 * 62) * 3600);
    }
    let sql = match period {
        "week" => "SELECT CAST(strftime('%s','now','localtime','start of day','-6 days','utc') AS INTEGER)".to_string(),
        "cycle" => {
            let d = cycle_day(conn) - 1;
            format!(
                "SELECT CAST(CASE WHEN CAST(strftime('%d','now','localtime') AS INTEGER) > {d}
                   THEN strftime('%s','now','localtime','start of month','+{d} days','utc')
                   ELSE strftime('%s','now','localtime','start of month','-1 month','+{d} days','utc') END AS INTEGER)"
            )
        }
        _ => "SELECT CAST(strftime('%s','now','localtime','start of day','utc') AS INTEGER)".to_string(),
    };
    conn.query_row(&sql, [], |r| r.get(0))
}

pub struct Totals {
    pub pc_rx: i64,
    pub pc_tx: i64,
    pub mob_rx: i64,
    pub mob_tx: i64,
    pub teth_rx: i64,
    pub teth_tx: i64,
    pub phone_secs: f64,
    pub secs: f64,
}

impl Totals {
    pub fn phone_own(&self) -> i64 {
        (self.mob_rx - self.teth_tx).max(0) + (self.mob_tx - self.teth_rx).max(0)
    }
}

pub fn totals(conn: &Connection, since: i64) -> rusqlite::Result<Totals> {
    conn.query_row(
        "SELECT COALESCE(SUM(pc_rx),0), COALESCE(SUM(pc_tx),0), COALESCE(SUM(mob_rx),0), COALESCE(SUM(mob_tx),0),
                COALESCE(SUM(teth_rx),0), COALESCE(SUM(teth_tx),0),
                COALESCE(SUM(CASE WHEN phone=1 THEN secs END),0), COALESCE(SUM(secs),0)
         FROM samples WHERE ts >= ?1",
        [since],
        |r| {
            Ok(Totals {
                pc_rx: r.get(0)?,
                pc_tx: r.get(1)?,
                mob_rx: r.get(2)?,
                mob_tx: r.get(3)?,
                teth_rx: r.get(4)?,
                teth_tx: r.get(5)?,
                phone_secs: r.get(6)?,
                secs: r.get(7)?,
            })
        },
    )
}

pub struct AppUse {
    pub app: String,
    pub rx: i64,
    pub tx: i64,
}

pub fn top_apps(conn: &Connection, table: &str, since: i64, limit: usize) -> rusqlite::Result<Vec<AppUse>> {
    let col = if table == "pc_apps" { "bucket" } else { "hour" };
    let sql = format!(
        "SELECT app, SUM(rx), SUM(tx) FROM {table} WHERE {col} > ?1 - 3600
         GROUP BY app ORDER BY SUM(rx)+SUM(tx) DESC LIMIT ?2"
    );
    let mut st = conn.prepare(&sql)?;
    let rows = st.query_map(params![since, limit as i64], |r| Ok(AppUse { app: r.get(0)?, rx: r.get(1)?, tx: r.get(2)? }))?;
    rows.collect()
}

pub fn live_json(conn: &Connection) -> Option<(i64, String)> {
    conn.query_row("SELECT ts, json FROM live WHERE id=1", [], |r| Ok((r.get(0)?, r.get(1)?))).optional().ok().flatten()
}

pub fn prune(conn: &Connection) {
    let now = crate::fmt::now();
    let _ = conn.execute("DELETE FROM samples WHERE ts < ?1", [now - 62 * 86400]);
    let _ = conn.execute("DELETE FROM phone_apps WHERE hour < ?1", [now - 400 * 86400]);
    let _ = conn.execute("DELETE FROM pc_apps WHERE bucket < ?1", [now - 400 * 86400]);
}

pub struct Bucket {
    pub pc: i64,
    pub own: i64,
    pub ping: Option<f64>,
    pub lost: i64,
    pub sent: i64,
}

pub fn buckets(conn: &Connection, since: i64, daily: bool, count: usize) -> rusqlite::Result<Vec<Bucket>> {
    let index = if daily {
        "CAST(julianday(date(ts,'unixepoch','localtime')) - julianday(date(?1,'unixepoch','localtime')) AS INTEGER)"
    } else {
        "(ts - ?1) / 3600"
    };
    let sql = format!(
        "SELECT {index} AS i, COALESCE(SUM(pc_rx+pc_tx),0),
                COALESCE(SUM(MAX(COALESCE(mob_rx,0)-COALESCE(teth_tx,0),0)+MAX(COALESCE(mob_tx,0)-COALESCE(teth_rx,0),0)),0),
                AVG(ping_avg), COALESCE(SUM(ping_lost),0), COALESCE(SUM(ping_sent),0)
         FROM samples WHERE ts >= ?1 GROUP BY i ORDER BY i"
    );
    let mut out: Vec<Bucket> = (0..count).map(|_| Bucket { pc: 0, own: 0, ping: None, lost: 0, sent: 0 }).collect();
    let mut st = conn.prepare(&sql)?;
    let rows = st.query_map([since], |r| {
        Ok((r.get::<_, i64>(0)?, Bucket { pc: r.get(1)?, own: r.get(2)?, ping: r.get(3)?, lost: r.get(4)?, sent: r.get(5)? }))
    })?;
    for row in rows {
        let (i, b) = row?;
        if let Some(slot) = usize::try_from(i).ok().and_then(|i| out.get_mut(i)) {
            *slot = b;
        }
    }
    Ok(out)
}

pub struct Slow {
    pub start: i64,
    pub end: i64,
    pub worst: i64,
    pub lost: i64,
    pub sent: i64,
}

pub fn slow_periods(conn: &Connection, since: i64, ping_ms: i64) -> rusqlite::Result<Vec<Slow>> {
    let mut st = conn.prepare("SELECT ts, secs, ping_avg, ping_max, ping_lost, ping_sent FROM samples WHERE ts >= ?1 ORDER BY ts")?;
    let rows = st.query_map([since], |r| {
        Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?, r.get::<_, Option<i64>>(2)?, r.get::<_, Option<i64>>(3)?, r.get::<_, i64>(4)?, r.get::<_, i64>(5)?))
    })?;
    let mut done: Vec<Slow> = Vec::new();
    let mut open: Option<Slow> = None;
    for row in rows {
        let (ts, secs, avg, max, lost, sent) = row?;
        let slow = avg.is_some_and(|p| p > ping_ms) || (sent > 0 && lost * 2 >= sent);
        if open.as_ref().is_some_and(|p| !slow || ts - p.end > 60) {
            done.extend(open.take());
        }
        if slow {
            let p = open.get_or_insert(Slow { start: ts - secs as i64, end: ts, worst: 0, lost: 0, sent: 0 });
            p.end = ts;
            p.worst = p.worst.max(max.unwrap_or(0));
            p.lost += lost;
            p.sent += sent;
        }
    }
    done.extend(open);
    Ok(done)
}

pub fn local_text(conn: &Connection, ts: i64, pattern: &str) -> String {
    conn.query_row("SELECT strftime(?2, ?1, 'unixepoch', 'localtime')", params![ts, pattern], |r| r.get(0)).unwrap_or_default()
}

pub fn days_in_cycle(conn: &Connection, since: i64) -> i64 {
    conn.query_row(
        "SELECT CAST(julianday(date(?1,'unixepoch','localtime','+1 month')) - julianday(date(?1,'unixepoch','localtime')) AS INTEGER)",
        [since],
        |r| r.get(0),
    )
    .unwrap_or(30)
}

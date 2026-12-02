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

pub fn bytes(b: i64) -> String {
    let b = b.max(0) as f64;
    if b < 1024.0 {
        format!("{b:.0} B")
    } else if b < 1024.0 * 1024.0 {
        format!("{:.0} KB", b / 1024.0)
    } else if b < 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1} MB", b / 1024.0 / 1024.0)
    } else {
        format!("{:.2} GB", b / 1024.0 / 1024.0 / 1024.0)
    }
}

pub fn rate(bps: f64) -> String {
    let kb = bps.max(0.0) / 1024.0;
    if kb < 1000.0 { format!("{kb:.0} KB/s") } else { format!("{:.1} MB/s", kb / 1024.0) }
}

pub fn mbps(bps: f64) -> String {
    format!("{:.1} Mbps", bps.max(0.0) * 8.0 / 1_000_000.0)
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

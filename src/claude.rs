use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use rusqlite::Connection;
use serde_json::{Value, json};

use crate::db;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const SERVER: &str = "netsight";
const DESKTOP: &str = "desktop";
const START: &str = "<!-- netsight:start -->";
const END: &str = "<!-- netsight:end -->";
const GUIDE: &str = "## NetSight (internet and phone data)

The netsight MCP server sees this PC's internet use and the Android phone it tethers through, live and as history.

1. Use it for any question about the connection: lag, ping, slow internet, speed, data used, which app is using the internet, phone signal, mobile data left this cycle, or game mode. Check it before guessing.
2. Its tools are deferred, load them first. Call ToolSearch with: select:mcp__netsight__live_status,mcp__netsight__usage,mcp__netsight__top_apps,mcp__netsight__history,mcp__netsight__slow_periods,mcp__netsight__game_mode
3. Start with live_status. Use usage and top_apps for data totals, history and slow_periods for past problems, game_mode to see or switch game mode.
4. Byte rates are bytes per second. The phone's own use excludes what it forwards to the PC.";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mcp {
    Missing,
    Stale,
    Ready,
}

#[derive(Clone)]
pub struct Target {
    pub key: String,
    pub name: String,
    pub path: String,
    pub mcp: Mcp,
    pub guide: Option<bool>,
}

impl Target {
    pub fn connected(&self) -> bool {
        self.mcp == Mcp::Ready && self.guide != Some(false)
    }
}

fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default()
}

fn default_dir() -> PathBuf {
    home().join(".claude")
}

fn same(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.display().to_string().trim_end_matches(['\\', '/']).replace('/', "\\").to_lowercase();
    norm(a) == norm(b)
}

fn config_file(dir: &Path) -> PathBuf {
    if same(dir, &default_dir()) { home().join(".claude.json") } else { dir.join(".claude.json") }
}

fn desktop_file() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("APPDATA")?).join("Claude");
    dir.is_dir().then(|| dir.join("claude_desktop_config.json"))
}

fn exe() -> String {
    std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default()
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

fn list(conn: &Connection, key: &str) -> Vec<String> {
    db::meta_get(conn, key).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn set_list(conn: &Connection, key: &str, items: &[String]) {
    db::meta_set(conn, key, &json!(items).to_string());
}

fn dirs(conn: &Connection) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    let mut add = |p: PathBuf| {
        if p.is_dir() && !found.iter().any(|f| same(f, &p)) {
            found.push(p);
        }
    };
    add(default_dir());
    if let Some(d) = std::env::var_os("CLAUDE_CONFIG_DIR") {
        add(PathBuf::from(d));
    }
    let settings = read_json(&crate::data_dir().join("settings.json")).unwrap_or_default();
    for d in settings["claude_config_dirs"].as_array().into_iter().flatten().filter_map(|d| d.as_str()) {
        add(PathBuf::from(d));
    }
    for d in list(conn, "claude_dirs") {
        add(PathBuf::from(d));
    }
    found
}

fn mcp_state(server: &Value) -> Mcp {
    match server["command"].as_str() {
        Some(cmd) if same(Path::new(cmd), Path::new(&exe())) => Mcp::Ready,
        Some(_) => Mcp::Stale,
        None => Mcp::Missing,
    }
}

fn dir_mcp(dir: &Path) -> Mcp {
    read_json(&config_file(dir)).map_or(Mcp::Missing, |v| mcp_state(&v["mcpServers"][SERVER]))
}

fn has_guide(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join("CLAUDE.md")).is_ok_and(|t| t.contains(START))
}

fn pretty_path(p: &Path) -> String {
    let full = p.display().to_string();
    let home = home().display().to_string();
    match full.strip_prefix(&home) {
        Some(rest) if !home.is_empty() => format!("~{rest}"),
        _ => full,
    }
}

pub fn targets(conn: &Connection) -> Vec<Target> {
    let mut out: Vec<Target> = dirs(conn)
        .into_iter()
        .map(|d| Target {
            key: d.display().to_string(),
            name: if same(&d, &default_dir()) { "Claude Code".into() } else { "Claude Code profile".into() },
            path: pretty_path(&d),
            mcp: dir_mcp(&d),
            guide: Some(has_guide(&d)),
        })
        .collect();
    if let Some(file) = desktop_file() {
        out.push(Target {
            key: DESKTOP.into(),
            name: "Claude Desktop".into(),
            path: pretty_path(&file),
            mcp: read_json(&file).map_or(Mcp::Missing, |v| mcp_state(&v["mcpServers"][SERVER])),
            guide: None,
        });
    }
    out
}

fn find_cli() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).flat_map(|d| [d.join("claude.exe"), d.join("claude.cmd")]).collect())
        .unwrap_or_default();
    candidates.push(home().join(r".local\bin\claude.exe"));
    if let Some(a) = std::env::var_os("APPDATA") {
        candidates.push(PathBuf::from(a).join(r"npm\claude.cmd"));
    }
    candidates.into_iter().find(|p| p.is_file())
}

fn run_cli(cli: &Path, dir: &Path, args: &[&str]) -> bool {
    let mut cmd = if cli.extension().is_some_and(|e| e.eq_ignore_ascii_case("cmd")) {
        let mut c = Command::new("cmd.exe");
        c.arg("/c").arg(cli);
        c
    } else {
        Command::new(cli)
    };
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW);
    if same(dir, &default_dir()) {
        cmd.env_remove("CLAUDE_CONFIG_DIR");
    } else {
        cmd.env("CLAUDE_CONFIG_DIR", dir);
    }
    cmd.status().is_ok_and(|s| s.success())
}

fn edit_json(path: &Path, change: impl FnOnce(&mut serde_json::Map<String, Value>)) -> bool {
    let mut v = match std::fs::read_to_string(path) {
        Ok(text) => match serde_json::from_str::<Value>(&text) {
            Ok(v) if v.is_object() => v,
            _ => return false,
        },
        Err(_) => json!({}),
    };
    let Some(root) = v.as_object_mut() else { return false };
    change(root);
    serde_json::to_string_pretty(&v).is_ok_and(|text| std::fs::write(path, text + "\n").is_ok())
}

fn server_entry() -> Value {
    json!({"type": "stdio", "command": exe(), "args": ["mcp"], "env": {}})
}

fn set_server(path: &Path, on: bool) -> bool {
    edit_json(path, |root| {
        let servers = root.entry("mcpServers").or_insert_with(|| json!({}));
        if let Some(s) = servers.as_object_mut() {
            if on {
                s.insert(SERVER.into(), server_entry());
            } else {
                s.remove(SERVER);
            }
        }
    })
}

fn register(dir: &Path) -> bool {
    let state = dir_mcp(dir);
    if state == Mcp::Ready {
        return true;
    }
    if let Some(cli) = find_cli() {
        if state == Mcp::Stale {
            run_cli(&cli, dir, &["mcp", "remove", SERVER, "--scope", "user"]);
        }
        let exe = exe();
        run_cli(&cli, dir, &["mcp", "add", SERVER, "--scope", "user", "--", &exe, "mcp"]);
        if dir_mcp(dir) == Mcp::Ready {
            return true;
        }
    }
    set_server(&config_file(dir), true) && dir_mcp(dir) == Mcp::Ready
}

fn unregister(dir: &Path) {
    if dir_mcp(dir) == Mcp::Missing {
        return;
    }
    if let Some(cli) = find_cli() {
        run_cli(&cli, dir, &["mcp", "remove", SERVER, "--scope", "user"]);
    }
    if dir_mcp(dir) != Mcp::Missing {
        set_server(&config_file(dir), false);
    }
}

fn block() -> String {
    format!("{START}\n{GUIDE}\n{END}")
}

fn without_guide(text: &str) -> String {
    match (text.find(START), text.find(END)) {
        (Some(a), Some(b)) if b > a => format!("{}{}", text[..a].trim_end(), &text[b + END.len()..]),
        _ => text.to_string(),
    }
}

fn write_guide(dir: &Path) {
    let path = dir.join("CLAUDE.md");
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    let new = match (old.find(START), old.find(END)) {
        (Some(a), Some(b)) if b > a => format!("{}{}{}", &old[..a], block(), &old[b + END.len()..]),
        _ if old.trim().is_empty() => format!("{}\n", block()),
        _ => format!("{}\n\n{}\n", old.trim_end(), block()),
    };
    if new != old {
        let _ = std::fs::write(&path, new);
    }
}

fn remove_guide(dir: &Path) {
    let path = dir.join("CLAUDE.md");
    let Ok(old) = std::fs::read_to_string(&path) else { return };
    let new = without_guide(&old);
    if new != old {
        let _ = std::fs::write(&path, if new.trim().is_empty() { String::new() } else { format!("{}\n", new.trim_end()) });
    }
}

fn set_removed(conn: &Connection, key: &str, removed: bool) {
    let mut keys = list(conn, "claude_removed");
    keys.retain(|k| k != key);
    if removed {
        keys.push(key.to_string());
    }
    set_list(conn, "claude_removed", &keys);
}

pub fn connect(conn: &Connection, key: &str) {
    set_removed(conn, key, false);
    if key == DESKTOP {
        if let Some(file) = desktop_file() {
            set_server(&file, true);
        }
        return;
    }
    let dir = PathBuf::from(key);
    if register(&dir) {
        write_guide(&dir);
    }
}

pub fn disconnect(conn: &Connection, key: &str) {
    set_removed(conn, key, true);
    if key == DESKTOP {
        if let Some(file) = desktop_file() {
            set_server(&file, false);
        }
        return;
    }
    let dir = PathBuf::from(key);
    unregister(&dir);
    remove_guide(&dir);
}

pub fn auto_enabled(conn: &Connection) -> bool {
    db::meta_get(conn, "claude_auto").as_deref() != Some("off")
}

pub fn set_auto(conn: &Connection, on: bool) {
    db::meta_set(conn, "claude_auto", if on { "on" } else { "off" });
}

pub fn auto_connect() {
    let Ok(conn) = db::open() else { return };
    if !auto_enabled(&conn) {
        return;
    }
    let removed = list(&conn, "claude_removed");
    for t in targets(&conn) {
        if !t.connected() && !removed.contains(&t.key) {
            connect(&conn, &t.key);
        }
    }
}

pub fn learn_config_dir() {
    let Some(dir) = std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).filter(|d| d.is_dir()) else { return };
    let Ok(conn) = db::open() else { return };
    let mut known = list(&conn, "claude_dirs");
    if !known.iter().any(|k| same(Path::new(k), &dir)) {
        known.push(dir.display().to_string());
        set_list(&conn, "claude_dirs", &known);
    }
    let key = dir.display().to_string();
    if auto_enabled(&conn) && !list(&conn, "claude_removed").contains(&key) && !has_guide(&dir) {
        write_guide(&dir);
    }
}

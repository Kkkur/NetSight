#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod admin;
mod claude;
mod collect;
mod db;
mod fmt;
mod mcp;
mod tray;
mod ui;

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const DETACHED_PROCESS: u32 = 0x0000_0008;

fn main() {
    let arg = std::env::args().nth(1).unwrap_or_default();
    match arg.as_str() {
        "--collect" => collect::run(),
        "--install" => admin::install(),
        "mcp" => {
            ensure_collector();
            std::thread::spawn(claude::learn_config_dir);
            mcp::run();
        }
        _ => {
            ensure_collector();
            if !focus_existing_window() {
                ui::run();
            }
        }
    }
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let dir = base.join("NetSight");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn ensure_collector() {
    if collect::is_running() {
        return;
    }
    if let Ok(exe) = std::env::current_exe() {
        let _ = Command::new(exe)
            .arg("--collect")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
            .spawn();
    }
}

pub fn run_hidden(program: &std::path::Path, args: &[&str]) -> Option<String> {
    let out = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    (out.status.success() || !out.stdout.is_empty()).then(|| String::from_utf8_lossy(&out.stdout).replace('\r', ""))
}

fn focus_existing_window() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SW_RESTORE, SetForegroundWindow, ShowWindow};
    use windows::core::w;
    let Ok(lock) = std::fs::File::options().create(true).truncate(false).write(true).open(data_dir().join("window.lock")) else {
        return false;
    };
    if lock.try_lock().is_ok() {
        std::mem::forget(lock);
        return false;
    }
    if let Ok(hwnd) = unsafe { FindWindowW(None, w!("NetSight")) } {
        unsafe {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        }
    }
    true
}

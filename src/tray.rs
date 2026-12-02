use std::sync::{Arc, Mutex};

use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, MSG, SetTimer, TranslateMessage, WM_TIMER};

use crate::run_hidden;

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

pub type Status = Arc<Mutex<String>>;

fn reg() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join(r"System32\reg.exe")
}

pub fn autostart_enabled() -> bool {
    if let Some(enabled) = crate::admin::task_state() {
        return enabled;
    }
    run_hidden(&reg(), &["query", RUN_KEY, "/v", "NetSight"]).is_some_and(|o| o.contains("NetSight"))
}

pub fn set_autostart(on: bool) {
    if crate::admin::task_state().is_some() {
        crate::admin::set_task_enabled(on);
        return;
    }
    let reg = reg();
    if on {
        if let Ok(exe) = std::env::current_exe() {
            let value = format!("\"{}\" --collect", exe.display());
            let _ = run_hidden(&reg, &["add", RUN_KEY, "/v", "NetSight", "/t", "REG_SZ", "/d", &value, "/f"]);
        }
    } else {
        let _ = run_hidden(&reg, &["delete", RUN_KEY, "/v", "NetSight", "/f"]);
    }
}

fn open_window() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).spawn();
    }
}

pub fn run(status: Status) {
    let menu = Menu::new();
    let open = MenuItem::new("Open NetSight", true, None);
    let info = MenuItem::new("Starting…", false, None);
    let autostart = CheckMenuItem::new("Start with Windows", true, autostart_enabled(), None);
    let quit = MenuItem::new("Quit NetSight", true, None);
    let conn = crate::db::open().ok();
    let mode = conn.as_ref().and_then(|c| crate::db::meta_get(c, "gm_mode")).unwrap_or_else(|| "auto".into());
    let gm_auto = CheckMenuItem::new("Auto (when a game is running)", true, mode == "auto", None);
    let gm_on = CheckMenuItem::new("Always on", true, mode == "on", None);
    let gm_off = CheckMenuItem::new("Off", true, mode == "off", None);
    let gm_edit = MenuItem::new("Edit games and apps…", true, None);
    let game_menu = Submenu::new("Game mode", true);
    let _ = game_menu.append_items(&[&gm_auto, &gm_on, &gm_off, &PredefinedMenuItem::separator(), &gm_edit]);
    let elevate = MenuItem::new("Enable admin features (live app speeds, upload caps)…", true, None);
    let _ = menu.append_items(&[&open, &info, &PredefinedMenuItem::separator(), &game_menu]);
    if !crate::admin::is_elevated() {
        let _ = menu.append(&elevate);
    }
    let _ = menu.append_items(&[&PredefinedMenuItem::separator(), &autostart, &PredefinedMenuItem::separator(), &quit]);

    let icon = Icon::from_resource(1, None).ok();
    let mut builder = TrayIconBuilder::new().with_menu(Box::new(menu)).with_menu_on_left_click(false).with_tooltip("NetSight");
    if let Some(icon) = icon {
        builder = builder.with_icon(icon);
    }
    let Ok(tray) = builder.build() else { return };

    unsafe { SetTimer(None, 0, 1000, None) };
    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
            match ev {
                TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } => open_window(),
                TrayIconEvent::DoubleClick { .. } => open_window(),
                _ => {}
            }
        }
        while let Ok(ev) = MenuEvent::receiver().try_recv() {
            if ev.id == *open.id() {
                open_window();
            } else if ev.id == *autostart.id() {
                set_autostart(autostart.is_checked());
            } else if ev.id == *quit.id() {
                crate::collect::undo_game_mode();
                std::process::exit(0);
            } else if ev.id == *gm_edit.id() {
                crate::collect::open_game_config();
            } else if ev.id == *elevate.id() {
                if crate::admin::request_install() {
                    crate::collect::undo_game_mode();
                    std::process::exit(0);
                }
            } else {
                for (item, value) in [(&gm_auto, "auto"), (&gm_on, "on"), (&gm_off, "off")] {
                    if ev.id == *item.id() {
                        if let Some(c) = &conn {
                            crate::db::meta_set(c, "gm_mode", value);
                        }
                        for (other, v) in [(&gm_auto, "auto"), (&gm_on, "on"), (&gm_off, "off")] {
                            other.set_checked(v == value);
                        }
                    }
                }
            }
        }
        if msg.message == WM_TIMER {
            let text = status.lock().map(|s| s.clone()).unwrap_or_default();
            if !text.is_empty() {
                let _ = tray.set_tooltip(Some(format!("NetSight\n{text}")));
                info.set_text(&text);
            }
        }
    }
}

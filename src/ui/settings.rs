use gpui::{AnyElement, AsyncApp, Context, Div, ElementId, FontWeight, ParentElement, SharedString, Styled, div, prelude::*, px};
use serde_json::json;

use super::data::Live;
use super::theme::{self, color, glyph, text};
use super::widgets::{button, card, chip, icon, list_card, note, pill, round_button, row, section, segmented, sub, switch};
use super::Dashboard;
use crate::claude::{self, Mcp, Target};
use crate::collect::settings::{self as user_settings, PING_TARGETS};
use crate::db;

pub struct Info {
    pub(super) claude: Vec<Target>,
    pub(super) claude_auto: bool,
    pub(super) autostart: bool,
    pub(super) ping: String,
    pub(super) cycle_day: Option<i64>,
    pub(super) cycle_now: i64,
    pub(super) phone_block: bool,
}

fn info() -> Info {
    let conn = db::open().ok();
    Info {
        claude: conn.as_ref().map(claude::targets).unwrap_or_default(),
        claude_auto: conn.as_ref().is_none_or(claude::auto_enabled),
        autostart: crate::tray::autostart_enabled(),
        ping: std::net::Ipv4Addr::from(user_settings::load().ping_target).to_string(),
        cycle_day: user_settings::load().cycle_day,
        cycle_now: conn.as_ref().map_or(1, db::cycle_day),
        phone_block: crate::collect::phone_block_enabled(),
    }
}

impl Dashboard {
    pub(super) fn act(&mut self, cx: &mut Context<Self>, work: impl FnOnce() + Send + 'static) {
        self.settings_busy = true;
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let fresh = cx
                .background_executor()
                .spawn(async move {
                    work();
                    info()
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.settings = Some(fresh);
                view.settings_busy = false;
                cx.notify();
            });
        })
        .detach();
    }

    fn edit(&mut self, change: impl FnOnce(&mut Info)) {
        if let Some(s) = self.settings.as_mut() {
            change(s);
        }
    }
}

fn id(base: &str, n: impl std::fmt::Display) -> ElementId {
    ElementId::Name(SharedString::from(format!("{base}-{n}")))
}

fn status(t: &Target) -> (&'static str, u32) {
    match (t.mcp, t.guide) {
        (Mcp::Ready, Some(false)) => ("No CLAUDE.md note", color::AMBER),
        (Mcp::Ready, _) => ("Connected", color::GREEN),
        (Mcp::Stale, _) => ("Old app path", color::AMBER),
        (Mcp::Missing, _) => ("Not connected", color::IDLE),
    }
}

fn claude_row(n: usize, t: &Target, busy: bool, cx: &mut Context<Dashboard>) -> Div {
    let (word, tone) = status(t);
    let key = t.key.clone();
    let connected = t.connected();
    let action = if busy {
        button(id("claude", n), "Working…", false, |_, _, _| {})
    } else {
        button(
            id("claude", n),
            if connected { "Remove" } else { "Connect" },
            !connected,
            cx.listener(move |this, _, _, cx| {
                let key = key.clone();
                this.act(cx, move || {
                    if let Ok(conn) = db::open() {
                        if connected { claude::disconnect(&conn, &key) } else { claude::connect(&conn, &key) }
                    }
                })
            }),
        )
    };
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .min_h(px(58.))
        .py(px(10.))
        .child(div().flex().flex_none().items_center().justify_center().size(px(32.)).rounded_full().bg(theme::hex(color::VIOLET, 0.18)).child(icon(glyph::PLUG, px(14.), theme::tone(color::VIOLET))))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(2.))
                .child(div().text_size(text::BODY).font_weight(FontWeight::MEDIUM).child(t.name.clone()))
                .child(div().font_family(theme::MONO).text_size(text::CAPTION).text_color(theme::secondary()).truncate().child(t.path.clone())),
        )
        .child(pill(word, tone))
        .child(action)
}

fn claude(d: &Dashboard, s: &Info, cx: &mut Context<Dashboard>) -> Div {
    let mut rows: Vec<AnyElement> = Vec::new();
    if s.claude.is_empty() {
        rows.push(row("Claude was not found", Some("Install Claude Code or Claude Desktop, then open this page again.".into()), div()).into_any_element());
    }
    for (n, t) in s.claude.iter().enumerate() {
        rows.push(claude_row(n, t, d.settings_busy, cx).into_any_element());
    }
    let auto = switch(d, cx, "claude-auto", s.claude_auto, |this, on, cx| {
        this.edit(|s| s.claude_auto = on);
        this.act(cx, move || {
            if let Ok(conn) = db::open() {
                claude::set_auto(&conn, on);
            }
            if on {
                claude::auto_connect();
            }
        })
    });
    rows.push(row("Connect automatically", Some("Connects Claude apps that NetSight finds later.".into()), auto).into_any_element());
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(list_card(rows))
        .child(div().px(px(4.)).child(note("NetSight adds its MCP server to Claude, and a short note to your global CLAUDE.md so Claude knows when to use it. Restart Claude Desktop after connecting it.")))
}

fn general(d: &Dashboard, live: &Live, s: &Info, cx: &mut Context<Dashboard>) -> Div {
    let autostart = switch(d, cx, "autostart", s.autostart, |this, on, cx| {
        this.edit(|s| s.autostart = on);
        this.act(cx, move || crate::tray::set_autostart(on))
    });
    let admin: AnyElement = if live.v["admin"].as_bool() == Some(true) {
        pill("On", color::GREEN).into_any_element()
    } else {
        button(
            "admin",
            "Enable…",
            true,
            cx.listener(|this, _, _, cx| {
                this.act(cx, || {
                    if crate::admin::request_install() {
                        crate::collect::request_stop();
                    }
                })
            }),
        )
        .into_any_element()
    };
    let folder = button("data", "Open", false, |_, _, _| {
        let _ = std::process::Command::new("explorer.exe").arg(crate::data_dir()).spawn();
    });
    list_card(vec![
        row("Start with Windows", None, autostart).into_any_element(),
        row("Admin features", Some("Live speeds per app and upload caps. One UAC prompt sets up a task that starts NetSight elevated.".into()), admin).into_any_element(),
        row("Data folder", Some(SharedString::from(crate::data_dir().display().to_string())), folder).into_any_element(),
    ])
}

fn measuring(d: &Dashboard, s: &Info, cx: &mut Context<Dashboard>) -> Div {
    let selected = PING_TARGETS.iter().position(|t| *t == s.ping);
    let pings = segmented(d, cx, "ping", &PING_TARGETS, selected, 76., false, |this, i, cx| {
        let target = PING_TARGETS[i];
        this.edit(|s| s.ping = target.to_string());
        this.act(cx, move || {
            user_settings::set("ping_target", json!(target));
        })
    });
    let custom = selected.is_none().then(|| chip(s.ping.clone()));

    let day = s.cycle_day.unwrap_or(s.cycle_now).clamp(1, 28);
    let set_day = |value: Option<i64>| {
        move |this: &mut Dashboard, cx: &mut Context<Dashboard>| {
            this.edit(|s| s.cycle_day = value);
            this.act(cx, move || {
                user_settings::set("data_cycle_day", json!(value));
            })
        }
    };
    let auto_set = set_day(None);
    let auto = segmented(d, cx, "cycle-auto", &["Auto"], s.cycle_day.is_none().then_some(0), 64., false, move |this, _, cx| auto_set(this, cx));
    let down = set_day(Some((day - 1).max(1)));
    let up = set_day(Some((day + 1).min(28)));
    let stepper = div()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(round_button("day-down", glyph::MINUS, cx.listener(move |this, _, _, cx| down(this, cx))))
        .child(div().w(px(52.)).text_center().text_size(text::FOOTNOTE).font_weight(FontWeight::SEMIBOLD).child(format!("Day {day}")))
        .child(round_button("day-up", glyph::PLUS, cx.listener(move |this, _, _, cx| up(this, cx))));

    list_card(vec![
        row("Ping target", Some("Where NetSight sends its pings. Changes apply within 30 seconds.".into()), div().flex().items_center().gap(px(8.)).children(custom).child(pings)).into_any_element(),
        row("Data cycle starts", Some("Auto reads the day from the phone's data limit settings.".into()), div().flex().items_center().gap(px(10.)).child(auto).child(stepper)).into_any_element(),
    ])
}

pub fn game_options(d: &Dashboard, live: &Live, cx: &mut Context<Dashboard>) -> Div {
    let config = live.v["game_mode"]["config_file"].as_str().unwrap_or("").to_string();
    let edit = button("gm-edit", "Edit…", false, |_, _, _| crate::collect::open_game_config());
    let games = row(
        "Games and apps",
        Some("Which games turn game mode on, and which apps it pauses or caps.".into()),
        edit,
    );
    let mut rows = vec![];
    match &d.settings {
        Some(s) => {
            let block = switch(d, cx, "phone-block", s.phone_block, |this, on, cx| {
                this.edit(|s| s.phone_block = on);
                this.act(cx, move || {
                    crate::collect::set_phone_block(on);
                })
            });
            rows.push(row("Block phone background data", Some("While game mode is on, phone apps can't use mobile data in the background.".into()), block).into_any_element());
        }
        None => rows.push(row("Block phone background data", Some("Loading…".into()), div()).into_any_element()),
    }
    rows.push(games.into_any_element());
    let mut col = div().flex().flex_col().gap(px(8.)).child(list_card(rows));
    if !config.is_empty() {
        col = col.child(div().px(px(4.)).font_family(theme::MONO).text_size(text::CAPTION).text_color(theme::tertiary()).truncate().child(config));
    }
    col
}

pub fn page(d: &Dashboard, live: &Live, cx: &mut Context<Dashboard>) -> AnyElement {
    let Some(s) = &d.settings else {
        return card().child(sub("Loading…")).into_any_element();
    };
    div()
        .flex()
        .flex_col()
        .gap(px(20.))
        .child(section("Claude", claude(d, s, cx)))
        .child(section("General", general(d, live, s, cx)))
        .child(section("Measuring", measuring(d, s, cx)))
        .into_any_element()
}

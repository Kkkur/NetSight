use gpui::{AnyElement, AsyncApp, Context, Div, ElementId, FontWeight, ParentElement, SharedString, Styled, div, prelude::*, px};
use serde_json::json;

use super::glass::{GlassExt as _, GlassStyle};
use super::theme::{self, color, glyph, radius, text};
use super::widgets::{button, card, card_title, chip, icon, line, pill, segment};
use super::{Dashboard, Live};
use crate::claude::{self, Mcp, Target};
use crate::collect::settings::{self as user_settings, PING_TARGETS};
use crate::db;

pub struct Info {
    claude: Vec<Target>,
    claude_auto: bool,
    autostart: bool,
    ping: String,
    cycle_day: Option<i64>,
    cycle_now: i64,
    phone_block: bool,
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
}

fn note(t: impl Into<SharedString>) -> Div {
    div().text_size(text::SM).line_height(px(17.)).text_color(theme::muted_fg()).child(t.into())
}

fn id(base: &str, n: impl std::fmt::Display) -> ElementId {
    ElementId::Name(SharedString::from(format!("{base}-{n}")))
}

fn track() -> Div {
    div().flex().flex_none().gap(px(3.)).p(px(3.)).glass(&GlassStyle::inset())
}

fn toggle(name: &'static str, on: bool, set: fn(bool), cx: &mut Context<Dashboard>) -> Div {
    let side = |label: &'static str, value: bool, cx: &mut Context<Dashboard>| {
        segment(id(name, label), label, on == value, false, cx.listener(move |this, _, _, cx| this.act(cx, move || set(value))))
    };
    track().child(side("On", true, cx)).child(side("Off", false, cx))
}

fn status(t: &Target) -> (&'static str, u32) {
    match (t.mcp, t.guide) {
        (Mcp::Ready, Some(false)) => ("No CLAUDE.md note", color::WARNING),
        (Mcp::Ready, _) => ("Connected", color::SUCCESS),
        (Mcp::Stale, _) => ("Old app path", color::WARNING),
        (Mcp::Missing, _) => ("Not connected", color::FAINT_FG),
    }
}

fn claude_row(n: usize, t: &Target, busy: bool, cx: &mut Context<Dashboard>) -> Div {
    let (label, tone) = status(t);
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
        .p(px(10.))
        .rounded(radius::LG)
        .bg(theme::white(0.03))
        .border_1()
        .border_color(theme::white(0.06))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(32.))
                .rounded(radius::MD)
                .bg(theme::hex(color::VIOLET, 0.16))
                .child(icon(glyph::NETWORK, px(14.), theme::hex(color::VIOLET, 1.0))),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(2.))
                .child(div().text_size(text::BASE).font_weight(FontWeight::SEMIBOLD).child(t.name.clone()))
                .child(div().font_family(theme::MONO).text_size(text::XS).text_color(theme::muted_fg()).truncate().child(t.path.clone())),
        )
        .child(pill(label, tone))
        .child(action)
}

fn claude_card(s: &Info, busy: bool, cx: &mut Context<Dashboard>) -> Div {
    let mut c = card()
        .child(card_title("Claude", color::VIOLET))
        .child(note("NetSight adds its MCP server to Claude, and a short note to your global CLAUDE.md so Claude knows when to use it."));
    if s.claude.is_empty() {
        c = c.child(note("Claude was not found on this PC. Install Claude Code or Claude Desktop, then open this page again."));
    }
    for (n, t) in s.claude.iter().enumerate() {
        c = c.child(claude_row(n, t, busy, cx));
    }
    c.child(line(
        "Connect automatically",
        toggle(
            "claude-auto",
            s.claude_auto,
            |on| {
                if let Ok(conn) = db::open() {
                    claude::set_auto(&conn, on);
                }
                if on {
                    claude::auto_connect();
                }
            },
            cx,
        ),
    ))
    .child(note("New Claude Code sessions pick up the change. Restart Claude Desktop after connecting it."))
}

fn general_card(live: &Live, s: &Info, cx: &mut Context<Dashboard>) -> Div {
    let admin: AnyElement = if live.v["admin"].as_bool() == Some(true) {
        pill("On", color::SUCCESS).into_any_element()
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
    card()
        .child(card_title("General", color::PRIMARY))
        .child(line("Start with Windows", toggle("autostart", s.autostart, crate::tray::set_autostart, cx)))
        .child(line("Admin features", admin))
        .child(note("Admin features add live speeds per app and upload caps. One UAC prompt sets up a task that starts NetSight elevated."))
        .child(line(
            "Data folder",
            button("data", "Open", false, |_, _, _| {
                let _ = std::process::Command::new("explorer.exe").arg(crate::data_dir()).spawn();
            }),
        ))
}

fn measure_card(s: &Info, cx: &mut Context<Dashboard>) -> Div {
    let mut pings = track();
    for target in PING_TARGETS {
        pings = pings.child(segment(
            id("ping", target),
            target,
            s.ping == target,
            false,
            cx.listener(move |this, _, _, cx| {
                this.act(cx, move || {
                    user_settings::set("ping_target", json!(target));
                })
            }),
        ));
    }
    let custom = (!PING_TARGETS.contains(&s.ping.as_str())).then(|| chip(s.ping.clone()));

    let day = s.cycle_day.unwrap_or(s.cycle_now).clamp(1, 28);
    let set_day = |label: &'static str, value: Option<i64>, on: bool, cx: &mut Context<Dashboard>| {
        segment(
            id("cycle", label),
            label,
            on,
            false,
            cx.listener(move |this, _, _, cx| {
                this.act(cx, move || {
                    user_settings::set("data_cycle_day", json!(value));
                })
            }),
        )
    };
    let cycle = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(track().child(set_day("Auto", None, s.cycle_day.is_none(), cx)))
        .child(
            track()
                .items_center()
                .child(set_day("−", Some((day - 1).max(1)), false, cx))
                .child(div().w(px(56.)).text_center().text_size(text::SM).font_weight(FontWeight::SEMIBOLD).child(format!("Day {day}")))
                .child(set_day("+", Some((day + 1).min(28)), false, cx)),
        );

    card()
        .child(card_title("Measuring", color::CYAN))
        .child(line("Ping target", div().flex().items_center().gap(px(8.)).children(custom).child(pings)))
        .child(line("Data cycle starts", cycle))
        .child(note("Auto reads the cycle day from the phone's data limit settings. Changes apply within 30 seconds."))
}

fn game_card(s: &Info, cx: &mut Context<Dashboard>) -> Div {
    card()
        .child(card_title("Game mode", color::SUCCESS))
        .child(line(
            "Block phone background data",
            toggle(
                "phone-block",
                s.phone_block,
                |on| {
                    crate::collect::set_phone_block(on);
                },
                cx,
            ),
        ))
        .child(line("Games and apps", button("gm-edit", "Edit…", false, |_, _, _| crate::collect::open_game_config())))
}

pub fn page(d: &Dashboard, live: &Live, cx: &mut Context<Dashboard>) -> AnyElement {
    let Some(s) = &d.settings else {
        return card().child(note("Loading…")).into_any_element();
    };
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(claude_card(s, d.settings_busy, cx))
        .child(general_card(live, s, cx))
        .child(measure_card(s, cx))
        .child(game_card(s, cx))
        .into_any_element()
}

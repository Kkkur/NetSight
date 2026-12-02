use gpui::{AnyElement, Context, Div, FontWeight, IntoElement, ParentElement, SharedString, Styled, div, prelude::*, px};
use serde_json::Value;

use super::glass::{GlassExt as _, GlassStyle, glass_card};
use super::theme::{self, color, glyph, radius, text};
use super::widgets::{Series, avatar, bar, big_value, card, card_title, chart, chip, heading, icon, line, rates, ring, segment, split_bar, sub};
use super::{Dashboard, Live, Page, SPARK_LEN};
use crate::{db, fmt};

fn short_app(name: &str) -> String {
    let known = [
        ("com.android.vending", "Play Store"),
        ("com.google.android.apps.photos", "Google Photos"),
        ("com.google.android.gms", "Google Play services"),
        ("com.google.android.youtube", "YouTube"),
        ("com.facebook.katana", "Facebook"),
        ("com.facebook.orca", "Messenger"),
        ("com.instagram.android", "Instagram"),
        ("com.whatsapp", "WhatsApp"),
        ("com.zhiliaoapp.musically", "TikTok"),
        ("com.spotify.music", "Spotify"),
        ("com.android.chrome", "Chrome"),
        ("org.telegram.messenger", "Telegram"),
        ("com.discord", "Discord"),
        ("com.netflix.mediaclient", "Netflix"),
        ("com.miui.msa.global", "Xiaomi ads (msa)"),
    ];
    if let Some((_, nice)) = known.iter().find(|(pkg, _)| *pkg == name) {
        return nice.to_string();
    }
    if name.contains('.') && !name.contains(' ') {
        name.rsplit('.').next().unwrap_or(name).to_string()
    } else {
        name.to_string()
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

fn exe_name(v: &Value) -> String {
    v.as_str().unwrap_or("?").trim_end_matches(".exe").to_string()
}

fn set_game_mode(mode: &'static str) {
    if let Ok(conn) = db::open() {
        db::meta_set(&conn, "gm_mode", mode);
    }
}

fn sinr_tone(sinr: Option<i64>) -> u32 {
    match sinr {
        Some(s) if s >= 13 => color::SUCCESS,
        Some(s) if s >= 0 => color::WARNING,
        Some(_) => color::DESTRUCTIVE,
        None => color::FAINT_FG,
    }
}

fn sinr_word(sinr: Option<i64>) -> &'static str {
    match sinr {
        Some(s) if s >= 13 => "Good",
        Some(s) if s >= 0 => "Fair",
        Some(_) => "Poor",
        None => "",
    }
}

fn sinr_share(sinr: Option<i64>) -> Option<f32> {
    sinr.map(|s| (s as f32 + 10.0) / 40.0)
}

fn db_text(x: Option<i64>) -> String {
    x.map_or("—".to_string(), |l| format!("{l} dB"))
}

fn phone_missing(live: &Live) -> bool {
    live.stale || live.v["phone"].is_null()
}

fn phone_hint(live: &Live) -> &'static str {
    if live.v["adb_found"].as_bool() == Some(false) { "adb not found" } else { "phone not on USB debugging" }
}

struct GameState {
    mode: String,
    active: bool,
    title: String,
    note: &'static str,
    tone: u32,
}

fn game_state(live: &Live) -> GameState {
    let gm = &live.v["game_mode"];
    let mode = gm["mode"].as_str().unwrap_or("auto").to_string();
    let active = gm["active"].as_bool() == Some(true);
    let (title, note, tone) = if active {
        let title = gm["game"].as_str().map_or("On".to_string(), |g| format!("On for {}", g.trim_end_matches(".exe")));
        (title, "Background apps are held back while you play.", color::SUCCESS)
    } else {
        match mode.as_str() {
            "off" => ("Off".to_string(), "Nothing is paused or capped.", color::FAINT_FG),
            "on" => ("Starting…".to_string(), "Turning on now.", color::WARNING),
            _ => ("Waiting for a game".to_string(), "Turns on by itself when a game starts.", color::PRIMARY),
        }
    };
    GameState { mode, active, title, note, tone }
}

pub fn header(page: Page, live: &Live) -> (String, String) {
    match page {
        Page::Overview => ("Overview".into(), "Live, updated every 2 seconds.".into()),
        Page::Apps => ("Apps".into(), "What is using the network right now.".into()),
        Page::Phone => {
            let p = &live.v["phone"];
            let parts: Vec<&str> = [p["model"].as_str(), p["carrier"].as_str(), p["network"].as_str()].into_iter().flatten().filter(|s| !s.is_empty()).collect();
            ("Phone".into(), if parts.is_empty() || live.stale { "The phone the PC is tethered to.".into() } else { parts.join(" · ") })
        }
        Page::Game => ("Game mode".into(), "Pauses and caps background traffic while you play.".into()),
        Page::Today => ("Today".into(), "Totals since midnight.".into()),
        Page::Settings => ("Settings".into(), "Claude, startup, and how NetSight measures.".into()),
    }
}

fn link_card(id: &'static str, page: Page, cx: &mut Context<Dashboard>) -> gpui::Stateful<Div> {
    card()
        .id(id)
        .cursor_pointer()
        .hover(|s| s.border_color(theme::white(0.16)))
        .on_click(cx.listener(move |this, _, _, cx| this.go(page, cx)))
}

fn badge_icon(glyph: char, tone: u32) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(24.))
        .rounded_full()
        .bg(theme::hex(tone, 0.16))
        .child(icon(glyph, px(11.), theme::hex(tone, 1.0)))
}

fn speed_block(glyph: char, label: &str, bps: f64, tone: u32) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .min_w(px(150.))
        .child(div().flex().items_center().gap(px(8.)).child(badge_icon(glyph, tone)).child(heading(label.to_string())))
        .child(big_value(&fmt::rate(bps), text::HERO, theme::fg()))
        .child(sub(fmt::mbps(bps)))
}

fn legend(label: &str, tone: u32) -> Div {
    div().flex().items_center().gap(px(6.)).text_size(text::SM).text_color(theme::muted_fg()).child(div().w(px(10.)).h(px(3.)).rounded_full().bg(theme::hex(tone, 1.0))).child(label.to_string())
}

fn traffic_chart(d: &Dashboard, height: f32) -> Div {
    let peak = d.spark.iter().chain(d.spark_up.iter()).copied().fold(0.0, f64::max);
    let max = peak.max(64.0 * 1024.0) * 1.15;
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(chart(
            vec![Series { values: d.spark_up.iter().copied().collect(), tone: color::VIOLET }, Series { values: d.spark.iter().copied().collect(), tone: color::PRIMARY }],
            max,
            SPARK_LEN,
            px(height),
        ))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(14.))
                .child(legend("Download", color::PRIMARY))
                .child(legend("Upload", color::VIOLET))
                .child(div().flex_1())
                .child(div().text_size(text::SM).text_color(theme::faint_fg()).child(format!("Last 3 minutes · peak {}", fmt::rate(peak)))),
        )
}

fn signal_ring(sinr: Option<i64>, band: &str, size: f32, stroke: f32) -> Div {
    let tone = sinr_tone(sinr);
    div().relative().flex_none().size(px(size)).child(ring(sinr_share(sinr), theme::hex(tone, 1.0), px(size), stroke)).child(
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .text_size(text::SM)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme::muted_fg())
            .child(band.to_string()),
    )
}

fn main_signal(live: &Live) -> (Option<i64>, &'static str, String) {
    let phone = &live.v["phone"];
    let nr = phone["nr"]["sinr"].as_i64();
    let lte = phone["lte"]["sinr"].as_i64();
    if phone_missing(live) {
        (None, "—", phone_hint(live).to_string())
    } else if nr.is_some() {
        (nr, "5G", format!("5G SINR · 4G {}", db_text(lte)))
    } else {
        (lte, "4G", "4G SINR · 13+ is good".to_string())
    }
}

fn app_row_now(a: &Value, max: f64) -> Div {
    let rate = |k: &str| a[k].as_f64().unwrap_or(0.0);
    let name = exe_name(&a["app"]);
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .h(px(46.))
        .px(px(10.))
        .rounded(radius::MD)
        .hover(|s| s.bg(theme::white(0.035)))
        .child(avatar(&name, 30.))
        .child(div().flex_1().min_w_0().text_size(text::MD).truncate().child(name))
        .child(div().w(px(92.)).flex_none().text_right().text_size(text::BASE).child(fmt::rate(rate("down_bps"))))
        .child(div().w(px(92.)).flex_none().text_right().text_size(text::BASE).text_color(theme::muted_fg()).child(fmt::rate(rate("up_bps"))))
        .child(div().w(px(110.)).flex_none().pl(px(14.)).child(split_bar((rate("down_bps") / max) as f32, (rate("up_bps") / max) as f32)))
}

fn sorted_apps(live: &Live) -> (Vec<Value>, f64) {
    let total = |a: &Value| a["down_bps"].as_f64().unwrap_or(0.0) + a["up_bps"].as_f64().unwrap_or(0.0);
    let mut apps = live.v["apps_now"].as_array().cloned().unwrap_or_default();
    apps.sort_by(|a, b| total(b).total_cmp(&total(a)));
    let max = apps.iter().map(total).fold(1.0, f64::max);
    (apps, max)
}

fn per_app_hint(live: &Live) -> Option<&'static str> {
    if live.v["per_app_live"].as_bool() == Some(true) {
        None
    } else if live.v["admin"].as_bool() == Some(true) {
        Some("Live per-app speeds could not start.")
    } else {
        Some("Turn on admin features in the tray menu to see live speeds per app.")
    }
}

fn notice(text_: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(14.))
        .py(px(12.))
        .rounded(radius::LG)
        .bg(theme::hex(color::PRIMARY, 0.10))
        .border_1()
        .border_color(theme::hex(color::PRIMARY, 0.28))
        .text_size(text::BASE)
        .child(icon(glyph::INFO, px(14.), theme::primary()))
        .child(div().flex_1().min_w_0().child(text_))
}

fn ranked(apps: &[(String, i64)], tone: u32, empty: &'static str) -> Div {
    let mut list = div().flex().flex_col().gap(px(10.));
    if apps.is_empty() {
        return list.child(sub(empty));
    }
    let top = apps.first().map_or(1, |a| a.1.max(1));
    for (name, bytes) in apps {
        let name = short_app(name);
        list = list.child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(avatar(&name, 26.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(5.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .text_size(text::BASE)
                                .child(div().flex_1().min_w_0().truncate().child(name))
                                .child(div().flex_none().text_color(theme::muted_fg()).child(fmt::bytes(*bytes))),
                        )
                        .child(bar(*bytes as f32 / top as f32, tone)),
                ),
        );
    }
    list
}

fn stat(label: &str, value: String, note: String, tone: u32) -> Div {
    card().flex_1().min_w_0().gap(px(6.)).child(card_title(label.to_string(), tone)).child(big_value(&value, text::BIG, theme::fg())).child(sub(note))
}

pub fn overview(d: &Dashboard, live: &Live, cx: &mut Context<Dashboard>) -> AnyElement {
    let down = live.f(&live.v["pc_down_bps"]);
    let up = live.f(&live.v["pc_up_bps"]);
    let hero = card()
        .gap(px(16.))
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(28.))
                .child(speed_block(glyph::DOWN, "Download", down, color::PRIMARY))
                .child(speed_block(glyph::UP, "Upload", up, color::VIOLET))
                .child(div().flex_1())
                .child(div().flex().flex_col().items_end().gap(px(4.)).max_w(px(220.)).child(heading("This PC")).child(sub(live.v["connection"]["adapter"].as_str().unwrap_or("—").to_string()))),
        )
        .child(traffic_chart(d, 120.));

    let ping = live.v["ping_ms"].as_i64();
    let loss = live.v["loss_pct_last_min"].as_i64().unwrap_or(0);
    let gateway = live.v["gateway_ms"].as_i64().map_or("—".into(), |g| format!("{g} ms"));
    let ping_label = live.v["ping_target"].as_str().filter(|t| !t.is_empty()).map_or("Ping".to_string(), |t| format!("Ping {t}"));
    let ping_value = if live.stale { "—".to_string() } else { ping.map_or("lost".into(), |p| format!("{p} ms")) };
    let ping_card = card()
        .flex_1()
        .min_w_0()
        .gap(px(8.))
        .child(card_title(ping_label, live.status_tone))
        .child(big_value(&ping_value, text::BIG, theme::hex(live.status_tone, 1.0)))
        .child(sub(format!("{loss}% lost · gateway {gateway}")));

    let (sig, band, note) = main_signal(live);
    let signal_card = link_card("signal", Page::Phone, cx)
        .flex_1()
        .min_w_0()
        .gap(px(8.))
        .child(card_title("Phone signal", sinr_tone(sig)))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(signal_ring(sig, band, 44., 4.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(big_value(&db_text(sig), text::LG, theme::hex(sinr_tone(sig), 1.0)))
                        .child(div().text_size(text::SM).text_color(theme::hex(sinr_tone(sig), 1.0)).child(sinr_word(sig))),
                ),
        )
        .child(sub(note));

    let gs = game_state(live);
    let game_card = link_card("game", Page::Game, cx)
        .flex_1()
        .min_w_0()
        .gap(px(8.))
        .when(gs.active, |c| c.glass(&GlassStyle::lit(color::SUCCESS)))
        .child(card_title("Game mode", gs.tone))
        .child(div().text_size(text::LG).font_weight(FontWeight::SEMIBOLD).text_color(theme::hex(gs.tone, if gs.active { 1.0 } else { 0.95 })).truncate().child(gs.title.clone()))
        .child(div().text_size(text::SM).text_color(theme::muted_fg()).child(format!("{} mode. {}", capital(&gs.mode), gs.note)));

    let (apps, max) = sorted_apps(live);
    let mut busiest = link_card("busiest", Page::Apps, cx).flex_1().min_w_0().gap(px(6.)).child(
        div().flex().items_center().justify_between().child(card_title("Busiest apps now", color::CYAN)).child(div().text_size(text::SM).text_color(theme::primary()).child("See all")),
    );
    if let Some(hint) = per_app_hint(live) {
        busiest = busiest.child(sub(hint).whitespace_normal());
    } else if apps.is_empty() {
        busiest = busiest.child(sub("Nothing is using the network."));
    } else {
        for a in apps.iter().take(4) {
            let name = exe_name(&a["app"]);
            let total = a["down_bps"].as_f64().unwrap_or(0.0) + a["up_bps"].as_f64().unwrap_or(0.0);
            busiest = busiest.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .h(px(30.))
                    .child(avatar(&name, 22.))
                    .child(div().flex_1().min_w_0().text_size(text::BASE).truncate().child(name))
                    .child(div().w(px(70.)).flex_none().child(bar((total / max) as f32, color::PRIMARY)))
                    .child(div().w(px(72.)).flex_none().text_right().text_size(text::SM).text_color(theme::muted_fg()).child(fmt::rate(total))),
            );
        }
    }

    let t = &d.today;
    let today_card = link_card("today", Page::Today, cx)
        .w(px(210.))
        .flex_none()
        .gap(px(10.))
        .child(card_title("Today", color::PRIMARY))
        .child(div().flex().flex_col().gap(px(2.)).child(sub("PC")).child(big_value(&fmt::bytes(t.pc), text::LG, theme::fg())))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(sub("Phone"))
                .child(big_value(&if t.phone_seen { fmt::bytes(t.cell) } else { "—".into() }, text::LG, theme::fg()))
                .child(sub(if t.phone_seen { format!("own apps {}", fmt::bytes(t.own)) } else { "not recorded".into() })),
        );

    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(hero)
        .child(div().flex().gap(px(14.)).child(ping_card).child(signal_card).child(game_card))
        .child(div().flex().items_start().gap(px(14.)).child(busiest).child(today_card))
        .into_any_element()
}

pub fn apps(d: &Dashboard, live: &Live) -> AnyElement {
    let (apps, max) = sorted_apps(live);
    let col = |w: f32, label: &'static str| div().w(px(w)).flex_none().flex().justify_end().child(heading(label));
    let hint = per_app_hint(live);
    let title = if hint.is_some() || apps.is_empty() { "Using the network now".to_string() } else { format!("Using the network now · {}", apps.len()) };
    let mut now = card().gap(px(4.)).child(
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(10.))
            .pb(px(6.))
            .child(div().flex_1().min_w_0().child(card_title(title, color::CYAN)))
            .when(hint.is_none(), |d| d.child(col(92., "Down")).child(col(92., "Up")).child(div().w(px(110.)).flex_none().pl(px(14.)).child(heading("Share")))),
    );
    if let Some(hint) = hint {
        now = now.child(notice(hint));
    } else if apps.is_empty() {
        now = now.child(div().px(px(10.)).py(px(12.)).child(sub("Nothing is using the network.")));
    } else {
        for (i, a) in apps.iter().take(15).enumerate() {
            if i > 0 {
                now = now.child(div().h(px(1.)).mx(px(10.)).bg(theme::white(0.04)));
            }
            now = now.child(app_row_now(a, max));
        }
    }
    let today = card().child(card_title("Most used on this PC today", color::PRIMARY)).child(ranked(&d.today.pc_apps, color::PRIMARY, "collecting…"));
    div().flex().flex_col().gap(px(14.)).child(now).child(today).into_any_element()
}

fn signal_block(label: &str, sinr: Option<i64>, rsrp: Option<i64>) -> Div {
    let tone = sinr_tone(sinr);
    div()
        .flex()
        .flex_1()
        .items_center()
        .gap(px(14.))
        .child(
            div().relative().flex_none().size(px(76.)).child(ring(sinr_share(sinr), theme::hex(tone, 1.0), px(76.), 6.)).child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .child(div().text_size(text::LG).font_weight(FontWeight::SEMIBOLD).text_color(theme::hex(tone, 1.0)).child(sinr.map_or("—".into(), |s| s.to_string())))
                    .child(div().text_size(text::XS).text_color(theme::muted_fg()).child("dB")),
            ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(3.))
                .min_w_0()
                .child(div().text_size(text::MD).font_weight(FontWeight::SEMIBOLD).child(format!("{label} SINR")))
                .child(div().text_size(text::SM).text_color(theme::hex(tone, 1.0)).child(if sinr.is_some() { sinr_word(sinr) } else { "not in use" }))
                .child(sub(rsrp.map_or("RSRP —".to_string(), |r| format!("RSRP {r} dBm")))),
        )
}

pub fn phone(d: &Dashboard, live: &Live) -> AnyElement {
    let t = &d.today;
    let today = card()
        .child(card_title("Today on the phone", color::VIOLET))
        .child(
            div()
                .flex()
                .gap(px(28.))
                .child(div().flex().flex_col().gap(px(2.)).child(sub("Cellular, all use")).child(big_value(&if t.phone_seen { fmt::bytes(t.cell) } else { "—".into() }, text::BIG, theme::fg())))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(sub("Phone's own apps"))
                        .child(big_value(&if t.phone_seen { fmt::bytes(t.own) } else { "—".into() }, text::BIG, theme::fg())),
                ),
        )
        .child(div().h(px(1.)).bg(theme::white(0.06)))
        .child(heading("Top phone apps"))
        .child(ranked(&t.phone_apps, color::VIOLET, if t.phone_seen { "phone apps idle" } else { "not recorded" }));

    if phone_missing(live) {
        let empty = card()
            .items_center()
            .py(px(36.))
            .gap(px(8.))
            .child(icon(glyph::PHONE, px(40.), theme::faint_fg()))
            .child(div().text_size(text::LG).font_weight(FontWeight::SEMIBOLD).child("No phone linked"))
            .child(sub(phone_hint(live)))
            .child(sub("Connect the phone with USB debugging on to see its traffic."));
        return div().flex().flex_col().gap(px(14.)).child(empty).child(today).into_any_element();
    }

    let p = &live.v["phone"];
    let signal = card()
        .child(card_title("Signal", sinr_tone(main_signal(live).0)))
        .child(
            div()
                .flex()
                .gap(px(16.))
                .child(signal_block("5G", p["nr"]["sinr"].as_i64(), p["nr"]["rsrp"].as_i64()))
                .child(signal_block("4G", p["lte"]["sinr"].as_i64(), p["lte"]["rsrp"].as_i64())),
        )
        .child(sub("Signal quality: 13 dB and up is good, 0 to 13 is fair, below 0 is poor."));

    let r = |k: &str| fmt::rate(live.f(&p[k]));
    let busiest = &p["busiest_app_last_min"];
    let traffic = card()
        .gap(px(10.))
        .child(card_title("Traffic now", color::PRIMARY))
        .child(line("Cellular", rates(r("cell_down_bps"), r("cell_up_bps"))))
        .child(line("Phone's own apps", rates(r("own_down_bps"), r("own_up_bps"))))
        .child(line("Forwarded to the PC", rates(r("to_pc_bps"), r("from_pc_bps"))))
        .child(line(
            "Busiest app, last minute",
            busiest["app"].as_str().map_or("—".to_string(), |a| format!("{} · {}", short_app(a), fmt::rate(live.f(&busiest["bps"])))),
        ));

    div().flex().flex_col().gap(px(14.)).child(signal).child(traffic).child(today).into_any_element()
}

fn chips(names: Vec<String>, empty: &'static str) -> AnyElement {
    if names.is_empty() {
        return div().text_size(text::BASE).text_color(theme::muted_fg()).child(empty).into_any_element();
    }
    div().flex().flex_wrap().justify_end().gap(px(6.)).children(names.into_iter().map(chip)).into_any_element()
}

pub fn game(live: &Live, cx: &mut Context<Dashboard>) -> AnyElement {
    let gs = game_state(live);
    let gm = &live.v["game_mode"];
    let names = |k: &str| gm[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).map(|s| s.trim_end_matches(".exe").to_string()).collect::<Vec<_>>()).unwrap_or_default();

    let mode = gs.mode.clone();
    let switch = |id: &'static str, label: &'static str, m: &'static str| {
        segment(id, label, mode == m, true, cx.listener(move |_, _, _, cx| {
            set_game_mode(m);
            cx.notify();
        }))
    };
    let track = div()
        .flex()
        .flex_none()
        .gap(px(3.))
        .p(px(3.))
        .glass(&GlassStyle::inset())
        .child(switch("gm-auto", "Auto", "auto"))
        .child(switch("gm-on", "On", "on"))
        .child(switch("gm-off", "Off", "off"));

    let style = if gs.active { GlassStyle::lit(color::SUCCESS) } else { GlassStyle::card() };
    let hero = glass_card(&style).flex().items_center().gap(px(16.)).p(px(20.)).child(
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(52.))
            .rounded_full()
            .bg(theme::hex(gs.tone, 0.16))
            .border_1()
            .border_color(theme::hex(gs.tone, 0.4))
            .when(gs.active, |d| d.shadow(super::widgets::glow(gs.tone, 22., 0.55)))
            .child(icon(glyph::GAME, px(22.), theme::hex(gs.tone, 1.0))),
    )
    .child(
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(px(3.))
            .child(div().text_size(px(20.)).font_weight(FontWeight::SEMIBOLD).text_color(if gs.active { theme::hex(gs.tone, 1.0) } else { theme::fg() }).truncate().child(gs.title.clone()))
            .child(sub(gs.note)),
    )
    .child(track);

    let caps = names("upload_caps");
    let caps_el: AnyElement = if caps.is_empty() && gm["upload_caps_need_admin"].as_bool() == Some(true) {
        div().text_size(text::BASE).text_color(theme::hex(color::WARNING, 1.0)).child("Need admin features").into_any_element()
    } else {
        chips(caps, "None")
    };
    let blocked = gm["phone_apps_blocked"].as_u64().unwrap_or(0);
    let details = card()
        .gap(px(12.))
        .child(card_title("What it is doing", gs.tone))
        .child(line("Paused apps", chips(names("paused_apps"), "None")))
        .child(line("Upload caps", caps_el))
        .child(line("Phone background data", if blocked > 0 { format!("Blocked for {blocked} apps") } else { "Not blocked".into() }));

    let config = gm["config_file"].as_str().unwrap_or("").to_string();
    let explain = |m: &str, what: &str| div().flex().gap(px(10.)).text_size(text::BASE).child(div().w(px(42.)).flex_none().font_weight(FontWeight::SEMIBOLD).child(m.to_string())).child(div().flex_1().text_color(theme::muted_fg()).child(what.to_string()));
    let help = card()
        .gap(px(10.))
        .child(card_title("Modes", color::PRIMARY))
        .child(explain("Auto", "Turns on when a game starts and off when it closes."))
        .child(explain("On", "Stays on until you switch it off."))
        .child(explain("Off", "Never pauses or caps anything. Every change is undone."))
        .when(!config.is_empty(), |c| {
            c.child(div().h(px(1.)).bg(theme::white(0.06))).child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(sub("Games and apps to pause are listed in"))
                    .child(div().font_family(theme::MONO).text_size(text::SM).text_color(theme::fg()).truncate().child(SharedString::from(config))),
            )
        });

    div().flex().flex_col().gap(px(14.)).child(hero).child(details).child(help).into_any_element()
}

pub fn today(d: &Dashboard) -> AnyElement {
    let t = &d.today;
    let stats = div()
        .flex()
        .gap(px(14.))
        .child(stat("PC", fmt::bytes(t.pc), "internet adapter".into(), color::PRIMARY))
        .child(stat("Phone", if t.phone_seen { fmt::bytes(t.cell) } else { "—".into() }, if t.phone_seen { "cellular, all use".into() } else { "not recorded".into() }, color::VIOLET))
        .child(stat("Phone's own apps", if t.phone_seen { fmt::bytes(t.own) } else { "—".into() }, "not counting the PC".into(), color::CYAN));
    let history = card().child(card_title("PC traffic", color::PRIMARY)).child(traffic_chart(d, 110.));
    let lists = div()
        .flex()
        .items_start()
        .gap(px(14.))
        .child(card().flex_1().min_w_0().child(card_title("Top PC apps", color::PRIMARY)).child(ranked(&t.pc_apps, color::PRIMARY, "collecting…")))
        .child(card().flex_1().min_w_0().child(card_title("Top phone apps", color::VIOLET)).child(ranked(&t.phone_apps, color::VIOLET, "phone apps idle")));
    div().flex().flex_col().gap(px(14.)).child(stats).child(history).child(lists).into_any_element()
}

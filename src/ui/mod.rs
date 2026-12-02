//! Small read-only dashboard window. Reads the collector's database; never collects itself.
//! The look is claude tools': glass cards over its GPU dither backdrop (patched gpui).

mod backdrop;
mod glass;
mod theme;
mod widgets;

use std::collections::VecDeque;
use std::time::Duration;

use gpui::{
    App, Application, AsyncApp, Bounds, Context, Div, Entity, FontWeight, Hsla, IntoElement, ParentElement, Render, ScrollHandle, SharedString,
    Styled, Task, TitlebarOptions, Window, WindowBackgroundAppearance, WindowBounds, WindowOptions, div, prelude::*, px, size,
};
use serde_json::Value;

use crate::{db, fmt};
use backdrop::Backdrop;
use glass::{GlassExt as _, GlassStyle, glass_card};
use theme::{color, radius, text};
use widgets::{area_graph, dot, heading, line, pill, ring, segment, slim_scroll, thin_bar};

const SPARK_LEN: usize = 90;

pub fn run() {
    Application::new().run(|cx: &mut App| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(480.), px(880.)), cx))),
            titlebar: Some(TitlebarOptions { title: Some("NetSight".into()), ..Default::default() }),
            // The backdrop paints every pixel; the root stays transparent so it shows.
            window_background: WindowBackgroundAppearance::Opaque,
            window_min_size: Some(size(px(400.), px(420.))),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| cx.new(|cx| Dashboard::new(window, cx))).expect("failed to open the NetSight window");
        cx.on_window_closed(|cx| cx.quit()).detach();
        cx.activate(true);
    });
}

#[derive(Default)]
struct Today {
    pc: i64,
    cell: i64,
    own: i64,
    phone_seen: bool,
    pc_apps: Vec<(String, i64)>,
    phone_apps: Vec<(String, i64)>,
}

fn read_live() -> Option<(i64, Value)> {
    let conn = db::open().ok()?;
    let (ts, raw) = db::live_json(&conn)?;
    Some((fmt::now() - ts, serde_json::from_str(&raw).ok()?))
}

fn read_today() -> Option<Today> {
    let conn = db::open().ok()?;
    let since = db::period_start(&conn, "today").ok()?;
    let t = db::totals(&conn, since).ok()?;
    let apps = |table| {
        db::top_apps(&conn, table, since, 8)
            .unwrap_or_default()
            .into_iter()
            .filter(|a| !a.app.starts_with("Tethering") && a.rx + a.tx >= 50 * 1024)
            .map(|a| (a.app, a.rx + a.tx))
            .take(5)
            .collect()
    };
    Some(Today {
        pc: t.pc_rx + t.pc_tx,
        cell: t.mob_rx + t.mob_tx,
        own: t.phone_own(),
        phone_seen: t.phone_secs > 0.0,
        pc_apps: apps("pc_apps"),
        phone_apps: apps("phone_apps"),
    })
}

struct Dashboard {
    live: Option<(i64, Value)>,
    spark: VecDeque<f64>,
    today: Today,
    backdrop: Entity<Backdrop>,
    scroll: ScrollHandle,
    _poll: Task<()>,
}

impl Dashboard {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let poll = cx.spawn(async move |this, cx: &mut AsyncApp| {
            let mut n = 0u32;
            loop {
                let live = cx.background_executor().spawn(async { read_live() }).await;
                let today = if n % 8 == 0 { cx.background_executor().spawn(async { read_today() }).await } else { None };
                let alive = this
                    .update(cx, |view, cx| {
                        if let Some((age, v)) = &live {
                            if *age < 15 {
                                view.spark.push_back(v["pc_down_bps"].as_f64().unwrap_or(0.0));
                                while view.spark.len() > SPARK_LEN {
                                    view.spark.pop_front();
                                }
                            }
                        }
                        view.live = live;
                        if let Some(t) = today {
                            view.today = t;
                        }
                        cx.notify();
                    })
                    .is_ok();
                if !alive {
                    break;
                }
                n += 1;
                cx.background_executor().timer(Duration::from_secs(2)).await;
            }
        });
        let backdrop = cx.new(|cx| Backdrop::new(window, cx));
        Self { live: None, spark: VecDeque::new(), today: Today::default(), backdrop, scroll: ScrollHandle::new(), _poll: poll }
    }
}

/// `com.google.android.youtube` reads better as `youtube`.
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
        None => color::MUTED_FG,
    }
}

/// A glass card with the standard padding.
fn card() -> Div {
    glass_card(&GlassStyle::surface()).flex().flex_col().gap(px(10.)).px(px(14.)).py(px(12.))
}

/// A section title with a small tone dot.
fn title(label: &str, tone: u32) -> Div {
    div().flex().items_center().gap(px(7.)).child(dot(tone, 6.)).child(heading(label.to_string()))
}

/// `4.5 MB/s` as a big number and a smaller unit.
fn big_value(value: &str, tone: Hsla) -> Div {
    let (num, unit) = value.rsplit_once(' ').unwrap_or((value, ""));
    div()
        .flex()
        .items_baseline()
        .gap(px(4.))
        .whitespace_nowrap()
        .child(div().text_size(text::BIG).font_weight(FontWeight::SEMIBOLD).text_color(tone).child(num.to_string()))
        .child(div().text_size(text::SM).text_color(theme::muted_fg()).child(unit.to_string()))
}

fn sub(text: impl Into<SharedString>) -> Div {
    div().text_size(text::XS).text_color(theme::muted_fg()).truncate().child(text.into())
}

/// A live number tile: title, big value, one small line.
fn tile(label: &str, tone: u32, value: &str, value_tone: Hsla, note: String) -> Div {
    card().flex_1().min_w_0().gap(px(6.)).child(title(label, tone)).child(big_value(value, value_tone)).child(sub(note))
}

/// One app row for the today lists.
fn app_rows(label: &str, apps: &[(String, i64)], empty: &str) -> Div {
    let mut list = div().flex().flex_col().flex_1().min_w_0().gap(px(6.)).child(heading(label.to_string()));
    if apps.is_empty() {
        list = list.child(sub(empty.to_string()));
    }
    let top = apps.first().map_or(1, |a| a.1.max(1));
    for (name, bytes) in apps {
        list = list.child(
            div()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(text::SM)
                        .child(div().flex_1().min_w_0().truncate().child(short_app(name)))
                        .child(div().flex_none().text_color(theme::muted_fg()).child(fmt::bytes(*bytes))),
                )
                .child(thin_bar(*bytes as f32 / top as f32)),
        );
    }
    list
}

/// Live per-app rows, Resource Monitor style: name, down, up, and a bar scaled to the busiest app.
fn apps_now(v: &Value) -> Div {
    let col = |w: f32, label: &'static str| div().w(px(w)).flex_none().text_right().child(heading(label));
    let mut list = card().gap(px(9.)).child(
        div().flex().items_center().child(div().flex_1().min_w_0().child(title("Apps using the network now", color::PRIMARY))).child(col(76., "↓ Down")).child(col(68., "↑ Up")),
    );
    if v["per_app_live"].as_bool() != Some(true) {
        let why = if v["admin"].as_bool() == Some(true) { "Live per-app speeds could not start." } else { "Turn on admin features in the tray menu to see live speeds per app." };
        return list.child(
            div()
                .px(px(10.))
                .py(px(8.))
                .rounded(radius::MD)
                .bg(theme::hex(color::PRIMARY, 0.10))
                .border_1()
                .border_color(theme::hex(color::PRIMARY, 0.25))
                .text_size(text::SM)
                .text_color(theme::fg())
                .child(why),
        );
    }
    let apps = v["apps_now"].as_array().cloned().unwrap_or_default();
    if apps.is_empty() {
        return list.child(sub("Nothing is using the network."));
    }
    let rate = |a: &Value, k: &str| a[k].as_f64().unwrap_or(0.0);
    let total = |a: &Value| rate(a, "down_bps") + rate(a, "up_bps");
    let max = apps.iter().map(total).fold(1.0, f64::max);
    for a in apps.iter().take(10) {
        let name = a["app"].as_str().unwrap_or("?").trim_end_matches(".exe").to_string();
        list = list.child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .text_size(text::BASE)
                        .child(div().flex_1().min_w_0().truncate().child(name))
                        .child(div().w(px(76.)).flex_none().text_right().child(fmt::rate(rate(a, "down_bps"))))
                        .child(div().w(px(68.)).flex_none().text_right().text_color(theme::muted_fg()).child(fmt::rate(rate(a, "up_bps")))),
                )
                .child(thin_bar((total(a) / max) as f32)),
        );
    }
    list
}

impl Dashboard {
    fn game_card(&self, v: &Value, cx: &mut Context<Self>) -> Div {
        let gm = &v["game_mode"];
        let mode = gm["mode"].as_str().unwrap_or("auto").to_string();
        let active = gm["active"].as_bool() == Some(true);
        let (state, tone) = if active {
            ("On", color::SUCCESS)
        } else {
            match mode.as_str() {
                "off" => ("Off", color::MUTED_FG),
                "on" => ("Starting", color::WARNING),
                _ => ("Waiting", color::PRIMARY),
            }
        };

        let switch = |id: &'static str, label: &'static str, m: &'static str| {
            segment(id, label, mode == m, cx.listener(move |_, _, _, cx| {
                set_game_mode(m);
                cx.notify();
            }))
        };
        let track = div()
            .flex()
            .flex_none()
            .gap(px(2.))
            .p(px(2.))
            .glass(&GlassStyle::tint())
            .rounded(radius::MD)
            .child(switch("gm-auto", "Auto", "auto"))
            .child(switch("gm-on", "On", "on"))
            .child(switch("gm-off", "Off", "off"));

        let style = if active { GlassStyle::lit(color::SUCCESS) } else { GlassStyle::surface() };
        let mut body = glass_card(&style).flex().flex_col().gap(px(8.)).px(px(14.)).py(px(12.)).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(dot(tone, 8.))
                        .child(div().text_size(text::BASE).font_weight(FontWeight::SEMIBOLD).child("Game mode"))
                        .child(div().text_size(text::SM).text_color(theme::hex(tone, 1.0)).child(state)),
                )
                .child(track),
        );

        let names = |k: &str| {
            gm[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).map(|s| s.trim_end_matches(".exe").to_string()).collect::<Vec<_>>().join(", ")).unwrap_or_default()
        };
        if active {
            let game = gm["game"].as_str().map(|g| g.trim_end_matches(".exe").to_string());
            body = body.child(line("Game", game.unwrap_or_else(|| "running".into())));
            let paused = names("paused_apps");
            if !paused.is_empty() {
                body = body.child(line("Paused", paused));
            }
            let caps = names("upload_caps");
            if !caps.is_empty() {
                body = body.child(line("Upload caps", caps));
            } else if gm["upload_caps_need_admin"].as_bool() == Some(true) {
                body = body.child(line("Upload caps", "need admin features"));
            }
            let blocked = gm["phone_apps_blocked"].as_u64().unwrap_or(0);
            if blocked > 0 {
                body = body.child(line("Phone", format!("background data blocked for {blocked} apps")));
            }
        } else {
            body = body.child(sub(match mode.as_str() {
                "off" => "Off. Nothing is paused or capped.",
                "on" => "Starting…",
                _ => "Waiting for a game to start.",
            }));
        }
        body
    }
}

impl Render for Dashboard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let empty = Value::Null;
        let (age, v) = match &self.live {
            Some((age, v)) => (*age, v),
            None => (i64::MAX, &empty),
        };
        let stale = age > 15;
        let f = |x: &Value| x.as_f64().unwrap_or(0.0);
        let ping = v["ping_ms"].as_i64();
        let loss = v["loss_pct_last_min"].as_i64().unwrap_or(0);

        let (status, status_tone) = if stale {
            ("Waiting for the collector".to_string(), color::MUTED_FG)
        } else if v["connection"].is_null() {
            ("No connection".to_string(), color::DESTRUCTIVE)
        } else {
            match ping {
                None => ("Pings lost".to_string(), color::DESTRUCTIVE),
                Some(p) if p > 150 || loss >= 20 => (format!("Slow · {p} ms"), color::WARNING),
                Some(p) => (format!("Good · {p} ms"), color::SUCCESS),
            }
        };
        let conn_text = if stale {
            "No live data yet".to_string()
        } else {
            let mut parts: Vec<String> = Vec::new();
            if let Some(k) = v["connection"]["kind"].as_str().filter(|k| !k.is_empty()) {
                parts.push(k.to_string());
            }
            if let Some(n) = v["phone"]["network"].as_str() {
                parts.push(n.to_string());
            }
            if let Some(c) = v["phone"]["carrier"].as_str().filter(|c| !c.is_empty()) {
                parts.push(c.to_string());
            }
            if parts.is_empty() { "Not connected".into() } else { parts.join(" · ") }
        };

        let header = glass_card(&GlassStyle::chrome())
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .px(px(16.))
            .py(px(12.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .gap(px(2.))
                    .child(div().text_size(text::LG).font_weight(FontWeight::BOLD).child("NetSight"))
                    .child(sub(conn_text)),
            )
            .child(pill(status, status_tone));

        // Live numbers.
        let down = f(&v["pc_down_bps"]);
        let up = f(&v["pc_up_bps"]);
        let fg = theme::fg();
        let speeds = div()
            .flex()
            .gap(px(10.))
            .child(tile("PC download", color::PRIMARY, &fmt::rate(down), fg, fmt::mbps(down)))
            .child(tile("PC upload", color::VIOLET, &fmt::rate(up), fg, fmt::mbps(up)));

        let gateway = v["gateway_ms"].as_i64().map_or("—".into(), |g| format!("{g} ms"));
        let ping_label = v["ping_target"].as_str().filter(|t| !t.is_empty()).map_or("Ping".to_string(), |t| format!("Ping {t}"));
        let ping_tile = tile(
            &ping_label,
            status_tone,
            &ping.map_or("lost".into(), |p| format!("{p} ms")),
            theme::hex(status_tone, 1.0),
            format!("{loss}% lost · gateway {gateway}"),
        );

        let phone = &v["phone"];
        let nr = phone["nr"]["sinr"].as_i64();
        let lte = phone["lte"]["sinr"].as_i64();
        let db_text = |x: Option<i64>| x.map_or("—".to_string(), |l| format!("{l} dB"));
        let (sig, sig_band, sig_note) = if phone.is_null() || stale {
            let why = if v["adb_found"].as_bool() == Some(false) { "adb not found" } else { "phone not on USB debugging" };
            (None, "", why.to_string())
        } else if nr.is_some() {
            (nr, "5G", format!("5G SINR · 4G {}", db_text(lte)))
        } else {
            (lte, "4G", "4G SINR · 13+ is good".to_string())
        };
        let sig_tone = sinr_tone(sig);
        let sig_word = match sig {
            Some(s) if s >= 13 => "Good",
            Some(s) if s >= 0 => "Fair",
            Some(_) => "Poor",
            None => "",
        };
        let signal_ring = div()
            .relative()
            .flex_none()
            .size(px(46.))
            .child(ring(sig.map(|s| (s as f32 + 10.0) / 40.0), theme::hex(sig_tone, 1.0), px(46.), 4.5))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(text::XS)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::muted_fg())
                    .child(if sig.is_some() { sig_band } else { "—" }),
            );
        let signal_tile = card()
            .flex_1()
            .min_w_0()
            .gap(px(6.))
            .child(title("Phone signal", sig_tone))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(signal_ring)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .items_baseline()
                                    .gap(px(6.))
                                    .child(big_value(&db_text(sig), theme::hex(sig_tone, 1.0)))
                                    .child(div().text_size(text::SM).text_color(theme::hex(sig_tone, 1.0)).child(sig_word)),
                            )
                            .child(sub(sig_note)),
                    ),
            );
        let quality = div().flex().gap(px(10.)).child(ping_tile).child(signal_tile);

        // Download history.
        let max = self.spark.iter().copied().fold(64.0 * 1024.0, f64::max);
        let peak = self.spark.iter().copied().fold(0.0, f64::max);
        let history = card()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(title("Download, last 3 minutes", color::PRIMARY))
                    .child(sub(format!("peak {}", fmt::rate(peak)))),
            )
            .child(area_graph(self.spark.iter().copied().collect(), max * 1.1, SPARK_LEN, px(64.)));

        // Phone line.
        let mut phone_card = card().gap(px(7.)).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(title("Phone", if phone.is_null() { color::MUTED_FG } else { color::SUCCESS }))
                .child(sub(phone["model"].as_str().unwrap_or("").to_string())),
        );
        if phone.is_null() {
            phone_card = phone_card.child(sub("Connect the phone with USB debugging on to see its traffic."));
        } else {
            let pair = |d: f64, u: f64| format!("↓ {}   ↑ {}", fmt::rate(d), fmt::rate(u));
            phone_card = phone_card
                .child(line("Own apps", pair(f(&phone["own_down_bps"]), f(&phone["own_up_bps"]))))
                .child(line("Forwarded to the PC", pair(f(&phone["to_pc_bps"]), f(&phone["from_pc_bps"]))));
            let busiest = &phone["busiest_app_last_min"];
            if let Some(app) = busiest["app"].as_str() {
                phone_card = phone_card.child(line("Busiest app", format!("{} · {}", short_app(app), fmt::rate(f(&busiest["bps"])))));
            }
        }

        let game_card = self.game_card(v, cx);
        let apps_card = apps_now(v);

        // Today.
        let today = &self.today;
        let total = |label: &str, value: String, note: String| div().flex().flex_col().flex_1().min_w_0().gap(px(2.)).child(heading(label.to_string())).child(big_value(&value, fg)).child(sub(note));
        let today_card = card()
            .gap(px(12.))
            .child(title("Today", color::PRIMARY))
            .child(
                div()
                    .flex()
                    .gap(px(14.))
                    .child(total("PC", fmt::bytes(today.pc), "internet adapter".into()))
                    .child(total(
                        "Phone",
                        if today.phone_seen { fmt::bytes(today.cell) } else { "—".into() },
                        if today.phone_seen { format!("own apps {}", fmt::bytes(today.own)) } else { "not recorded".into() },
                    )),
            )
            .child(div().h(px(1.)).bg(theme::border()))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(16.))
                    .child(app_rows("Top PC apps", &today.pc_apps, "collecting…"))
                    .child(app_rows("Top phone apps", &today.phone_apps, "phone apps idle")),
            );

        let footer = div()
            .flex()
            .justify_center()
            .pt(px(2.))
            .pb(px(4.))
            .text_size(text::XS)
            .text_color(theme::muted_fg())
            .child("Claude can read all of this through the netsight MCP server.");

        let content = div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .pl(px(12.))
            .pr(px(14.))
            .py(px(12.))
            .child(header)
            .child(speeds)
            .child(quality)
            .child(history)
            .child(phone_card)
            .child(game_card)
            .child(apps_card)
            .child(today_card)
            .child(footer);

        // No background here: the backdrop is the first child and paints the window.
        div()
            .relative()
            .size_full()
            .font_family(theme::SANS)
            .text_color(fg)
            .child(self.backdrop.clone())
            .child(div().absolute().top_0().left_0().size_full().child(slim_scroll("dashboard", &self.scroll, content)))
    }
}

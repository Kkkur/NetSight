mod backdrop;
mod glass;
mod pages;
mod settings;
mod theme;
mod widgets;

use std::collections::VecDeque;
use std::time::Duration;

use gpui::{
    App, Application, AsyncApp, Bounds, Context, Div, FontWeight, IntoElement, ParentElement, Render, ScrollHandle, Styled, Task, TitlebarOptions, Window,
    WindowBackgroundAppearance, WindowBounds, WindowControlArea, WindowOptions, div, linear_color_stop, linear_gradient, prelude::*, px, size,
};
use serde_json::Value;

use crate::{db, fmt};
use theme::{color, glyph, radius, text};
use widgets::{dot, icon, pill, slim_scroll};

const SPARK_LEN: usize = 90;

pub fn run() {
    Application::new().run(|cx: &mut App| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(900.), px(700.)), cx))),
            titlebar: Some(TitlebarOptions { title: Some("NetSight".into()), appears_transparent: true, ..Default::default() }),
            window_background: WindowBackgroundAppearance::Blurred,
            window_min_size: Some(size(px(760.), px(480.))),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            backdrop::smooth_blur(window);
            cx.new(Dashboard::new)
        }).expect("failed to open the NetSight window");
        cx.on_window_closed(|cx| cx.quit()).detach();
        cx.activate(true);
    });
}

#[derive(Default)]
pub struct Today {
    pub pc: i64,
    pub cell: i64,
    pub own: i64,
    pub phone_seen: bool,
    pub pc_apps: Vec<(String, i64)>,
    pub phone_apps: Vec<(String, i64)>,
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

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Overview,
    Apps,
    Phone,
    Game,
    Today,
    Settings,
}

impl Page {
    const ALL: [Page; 6] = [Page::Overview, Page::Apps, Page::Phone, Page::Game, Page::Today, Page::Settings];

    fn label(self) -> &'static str {
        match self {
            Page::Overview => "Overview",
            Page::Apps => "Apps",
            Page::Phone => "Phone",
            Page::Game => "Game mode",
            Page::Today => "Today",
            Page::Settings => "Settings",
        }
    }

    fn glyph(self) -> char {
        match self {
            Page::Overview => glyph::HOME,
            Page::Apps => glyph::APPS,
            Page::Phone => glyph::PHONE,
            Page::Game => glyph::GAME,
            Page::Today => glyph::HISTORY,
            Page::Settings => glyph::SETTINGS,
        }
    }
}

pub struct Dashboard {
    live: Option<(i64, Value)>,
    spark: VecDeque<f64>,
    spark_up: VecDeque<f64>,
    today: Today,
    page: Page,
    scroll: ScrollHandle,
    settings: Option<settings::Info>,
    settings_busy: bool,
    _poll: Task<()>,
}

impl Dashboard {
    fn new(cx: &mut Context<Self>) -> Self {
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
                                view.spark_up.push_back(v["pc_up_bps"].as_f64().unwrap_or(0.0));
                                while view.spark.len() > SPARK_LEN {
                                    view.spark.pop_front();
                                }
                                while view.spark_up.len() > SPARK_LEN {
                                    view.spark_up.pop_front();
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
        Self { live: None, spark: VecDeque::new(), spark_up: VecDeque::new(), today: Today::default(), page: Page::Overview, scroll: ScrollHandle::new(), settings: None, settings_busy: false, _poll: poll }
    }

    fn go(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.page != page {
            self.page = page;
            self.scroll = ScrollHandle::new();
            if page == Page::Settings {
                self.act(cx, || {});
            }
            cx.notify();
        }
    }
}

pub struct Live<'a> {
    pub v: &'a Value,
    pub stale: bool,
    pub status: String,
    pub status_tone: u32,
    pub connection: String,
}

impl<'a> Live<'a> {
    fn new(live: &'a Option<(i64, Value)>, empty: &'a Value) -> Self {
        let (age, v) = match live {
            Some((age, v)) => (*age, v),
            None => (i64::MAX, empty),
        };
        let stale = age > 15;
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
        let connection = if stale {
            "No live data yet".to_string()
        } else {
            let mut parts: Vec<String> = Vec::new();
            if let Some(k) = v["connection"]["kind"].as_str().filter(|k| !k.is_empty()) {
                parts.push(k.to_string());
            }
            if let Some(n) = v["phone"]["network"].as_str().filter(|n| !n.is_empty()) {
                parts.push(n.to_string());
            }
            if let Some(c) = v["phone"]["carrier"].as_str().filter(|c| !c.is_empty()) {
                parts.push(c.to_string());
            }
            if parts.is_empty() { "Not connected".into() } else { parts.join(" · ") }
        };
        Self { v, stale, status, status_tone, connection }
    }

    pub fn f(&self, x: &Value) -> f64 {
        x.as_f64().unwrap_or(0.0)
    }
}

fn caption_button(id: &'static str, glyph: char, area: WindowControlArea, danger: bool) -> impl IntoElement {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .w(px(46.))
        .h_full()
        .window_control_area(area)
        .text_color(theme::muted_fg())
        .hover(move |s| if danger { s.bg(theme::hex(0xc42b1c, 1.0)).text_color(theme::white(1.0)) } else { s.bg(theme::white(0.08)).text_color(theme::fg()) })
        .child(div().font_family(theme::ICONS).text_size(px(10.)).child(glyph.to_string()))
}

fn logo() -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(26.))
        .rounded(radius::MD)
        .bg(linear_gradient(135., linear_color_stop(theme::hex(color::CYAN, 1.0), 0.), linear_color_stop(theme::hex(color::VIOLET, 1.0), 1.)))
        .shadow(widgets::glow(color::PRIMARY, 14., 0.55))
        .child(icon(glyph::NETWORK, px(14.), theme::white(1.0)))
}

impl Dashboard {
    fn titlebar(&self, live: &Live, window: &Window) -> Div {
        let max_glyph = if window.is_maximized() { glyph::RESTORE } else { glyph::MAX };
        div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(44.))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .h_full()
                    .items_center()
                    .gap(px(10.))
                    .pl(px(16.))
                    .window_control_area(WindowControlArea::Drag)
                    .child(logo())
                    .child(div().text_size(text::MD).font_weight(FontWeight::SEMIBOLD).child("NetSight"))
                    .child(div().text_size(text::SM).text_color(theme::white(0.62)).truncate().child(live.connection.clone())),
            )
            .child(div().flex().items_center().h_full().pr(px(12.)).window_control_area(WindowControlArea::Drag).child(pill(live.status.clone(), live.status_tone)))
            .child(caption_button("min", glyph::MIN, WindowControlArea::Min, false))
            .child(caption_button("max", max_glyph, WindowControlArea::Max, false))
            .child(caption_button("close", glyph::CLOSE, WindowControlArea::Close, true))
    }

    fn sidebar(&self, live: &Live, cx: &mut Context<Self>) -> Div {
        let mut nav = div().flex().flex_col().gap(px(3.));
        for page in Page::ALL {
            let on = self.page == page;
            nav = nav.child(
                div()
                    .id(page.label())
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .h(px(38.))
                    .px(px(12.))
                    .rounded(radius::MD)
                    .cursor_pointer()
                    .text_size(text::BASE)
                    .when(on, |d| d.bg(theme::white(0.08)).text_color(theme::fg()).font_weight(FontWeight::SEMIBOLD))
                    .when(!on, |d| d.text_color(theme::white(0.78)).hover(|s| s.bg(theme::white(0.05)).text_color(theme::fg())))
                    .when(on, |d| {
                        d.child(div().absolute().left(px(0.)).top(px(11.)).w(px(3.)).h(px(16.)).rounded_full().bg(theme::primary()).shadow(widgets::glow(color::PRIMARY, 8., 0.8)))
                    })
                    .child(icon(page.glyph(), px(16.), if on { theme::primary() } else { theme::white(0.72) }))
                    .child(page.label())
                    .on_click(cx.listener(move |this, _, _, cx| this.go(page, cx))),
            );
        }
        let phone_tone = if live.v["phone"].is_null() || live.stale { color::FAINT_FG } else { color::SUCCESS };
        let admin_tone = if live.v["per_app_live"].as_bool() == Some(true) { color::SUCCESS } else { color::FAINT_FG };
        let gm_tone = if live.v["game_mode"]["active"].as_bool() == Some(true) { color::SUCCESS } else { color::FAINT_FG };
        let flag = |label: &'static str, tone: u32| div().flex().items_center().gap(px(8.)).text_size(text::SM).text_color(theme::white(0.72)).child(dot(tone, 6.)).child(label);
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(200.))
            .h_full()
            .px(px(12.))
            .pt(px(6.))
            .pb(px(14.))
            .gap(px(12.))
            .child(nav)
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(7.))
                    .px(px(12.))
                    .child(flag("Phone linked", phone_tone))
                    .child(flag("Live speeds per app", admin_tone))
                    .child(flag("Game mode active", gm_tone)),
            )
            .child(div().h(px(1.)).mx(px(12.)).bg(theme::white(0.06)))
            .child(div().px(px(12.)).text_size(text::XS).line_height(px(16.)).text_color(theme::white(0.5)).child("Claude can read all of this through the netsight MCP server."))
    }
}

impl Render for Dashboard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let empty = Value::Null;
        let live = Live::new(&self.live, &empty);
        let titlebar = self.titlebar(&live, window);
        let sidebar = self.sidebar(&live, cx);
        let page = match self.page {
            Page::Overview => pages::overview(self, &live, cx),
            Page::Apps => pages::apps(self, &live),
            Page::Phone => pages::phone(self, &live),
            Page::Game => pages::game(&live, cx),
            Page::Today => pages::today(self),
            Page::Settings => settings::page(self, &live, cx),
        };
        let (title, subtitle) = pages::header(self.page, &live);
        let body = div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .pl(px(24.))
            .pr(px(26.))
            .pt(px(20.))
            .pb(px(24.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(div().text_size(px(22.)).font_weight(FontWeight::SEMIBOLD).child(title))
                    .child(div().text_size(text::BASE).text_color(theme::muted_fg()).truncate().child(subtitle)),
            )
            .child(page);

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::hex(color::SHELL, 0.55))
            .font_family(theme::SANS)
            .text_color(theme::fg())
            .child(titlebar)
            .child(
                div().flex().flex_1().min_h_0().child(sidebar).child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .rounded_tl(radius::XL)
                        .border_t_1()
                        .border_l_1()
                        .border_color(theme::white(0.07))
                        .bg(theme::hex(color::SIDEBAR, 0.22))
                        .overflow_hidden()
                        .child(slim_scroll("page", &self.scroll, body)),
                ),
            )
    }
}

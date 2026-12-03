mod backdrop;
mod data;
mod glass;
mod motion;
mod pages;
mod settings;
mod theme;
mod widgets;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

use gpui::{
    AnimationExt, AnyElement, App, Application, AsyncApp, Bounds, Context, Div, FocusHandle, FontWeight, IntoElement, KeyDownEvent, ParentElement, Render, ScrollHandle, Styled, Task,
    TitlebarOptions, Window, WindowBackgroundAppearance, WindowBounds, WindowControlArea, WindowOptions, div, prelude::*, px, size,
};
use serde_json::Value;

use crate::fmt;
use data::{History, Live, Period, SPARK_LEN, Today, read_history, read_live, read_today, sinr_tone};
use glass::{Material, surface};
use motion::Glides;
use theme::{access, color, glyph, radius, text};
use widgets::{dot, icon, slim_scroll};

pub fn run() {
    Application::new().run(|cx: &mut App| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1040.), px(720.)), cx))),
            titlebar: Some(TitlebarOptions { title: Some("NetSight".into()), appears_transparent: true, ..Default::default() }),
            window_background: if access().opaque { WindowBackgroundAppearance::Opaque } else { WindowBackgroundAppearance::Blurred },
            window_min_size: Some(size(px(760.), px(480.))),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            backdrop::smooth_blur(window);
            cx.new(|cx| Dashboard::new(window, cx))
        })
        .expect("failed to open the NetSight window");
        cx.on_window_closed(|cx| cx.quit()).detach();
        cx.activate(true);
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Now,
    Phone,
    History,
    Game,
    Settings,
}

impl Page {
    const ALL: [Page; 5] = [Page::Now, Page::Phone, Page::History, Page::Game, Page::Settings];

    fn index(self) -> usize {
        Self::ALL.iter().position(|p| *p == self).unwrap_or(0)
    }

    fn label(self) -> &'static str {
        match self {
            Page::Now => "Now",
            Page::Phone => "Phone",
            Page::History => "History",
            Page::Game => "Game mode",
            Page::Settings => "Settings",
        }
    }

    fn glyph(self) -> char {
        match self {
            Page::Now => glyph::NOW,
            Page::Phone => glyph::PHONE,
            Page::History => glyph::HISTORY,
            Page::Game => glyph::GAME,
            Page::Settings => glyph::SETTINGS,
        }
    }
}

pub struct Dashboard {
    live: Option<(i64, Value)>,
    spark: VecDeque<f64>,
    spark_up: VecDeque<f64>,
    pings: VecDeque<Option<i64>>,
    today: Today,
    history: Option<History>,
    period: Period,
    bar_hover: Option<usize>,
    page: Page,
    turns: usize,
    scroll: ScrollHandle,
    settings: Option<settings::Info>,
    settings_busy: bool,
    gm_choice: Option<(&'static str, Instant)>,
    glides: RefCell<Glides>,
    focus: FocusHandle,
    _poll: Task<()>,
}

impl Dashboard {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus);
        let poll = cx.spawn(async move |this, cx: &mut AsyncApp| {
            let mut n = 0u32;
            loop {
                let live = cx.background_executor().spawn(async { read_live() }).await;
                let today = if n % 8 == 0 { cx.background_executor().spawn(async { read_today() }).await } else { None };
                let alive = this
                    .update(cx, |view, cx| {
                        view.take_live(live, today);
                        if n % 15 == 14 && view.page == Page::History {
                            view.load_history(cx);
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
        Self {
            live: None,
            spark: VecDeque::new(),
            spark_up: VecDeque::new(),
            pings: VecDeque::new(),
            today: Today::default(),
            history: None,
            period: Period::Today,
            bar_hover: None,
            page: Page::Now,
            turns: 0,
            scroll: ScrollHandle::new(),
            settings: None,
            settings_busy: false,
            gm_choice: None,
            glides: RefCell::new(Glides::default()),
            focus,
            _poll: poll,
        }
    }

    fn take_live(&mut self, live: Option<(i64, Value)>, today: Option<Today>) {
        if let Some((age, v)) = &live {
            if *age < 15 {
                self.spark.push_back(v["pc_down_bps"].as_f64().unwrap_or(0.0));
                self.spark_up.push_back(v["pc_up_bps"].as_f64().unwrap_or(0.0));
                self.pings.push_back(v["ping_ms"].as_i64());
                for buf in [&mut self.spark, &mut self.spark_up] {
                    while buf.len() > SPARK_LEN {
                        buf.pop_front();
                    }
                }
                while self.pings.len() > SPARK_LEN {
                    self.pings.pop_front();
                }
            }
        }
        self.live = live;
        if let Some(t) = today {
            self.today = t;
        }
    }

    pub fn glide(&self, key: &str, target: f32) -> f32 {
        self.glides.borrow_mut().get(key, target)
    }

    fn go(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.page == page {
            return;
        }
        self.page = page;
        self.turns += 1;
        self.scroll = ScrollHandle::new();
        self.bar_hover = None;
        match page {
            Page::Settings | Page::Game => self.act(cx, || {}),
            Page::History => self.load_history(cx),
            _ => {}
        }
        cx.notify();
    }

    fn set_period(&mut self, period: Period, cx: &mut Context<Self>) {
        if self.period != period {
            self.period = period;
            self.bar_hover = None;
            self.load_history(cx);
            cx.notify();
        }
    }

    fn load_history(&mut self, cx: &mut Context<Self>) {
        let period = self.period;
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let fresh = cx.background_executor().spawn(async move { read_history(period) }).await;
            let _ = this.update(cx, |view, cx| {
                if view.period == period {
                    if let Some(h) = fresh {
                        view.history = Some(h);
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn game_mode_shown(&self, live: &Live) -> String {
        match self.gm_choice {
            Some((m, at)) if at.elapsed() < Duration::from_secs(5) && live.game().mode != m => m.to_string(),
            _ => live.game().mode,
        }
    }

    fn choose_game_mode(&mut self, mode: &'static str, cx: &mut Context<Self>) {
        self.gm_choice = Some((mode, Instant::now()));
        cx.background_executor().spawn(async move { data::set_game_mode(mode) }).detach();
        cx.notify();
    }

    fn key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
        let m = &e.keystroke.modifiers;
        if !m.control {
            return;
        }
        let n = Page::ALL.len();
        let i = self.page.index();
        let next = match e.keystroke.key.as_str() {
            "tab" if m.shift => (i + n - 1) % n,
            "tab" => (i + 1) % n,
            k => match k.parse::<usize>() {
                Ok(d) if (1..=n).contains(&d) => d - 1,
                _ => return,
            },
        };
        self.go(Page::ALL[next], cx);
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
        .text_color(theme::secondary())
        .hover(move |s| if danger { s.bg(theme::hex(0xc42b1c, 1.0)).text_color(theme::white(1.0)) } else { s.bg(theme::white(0.08)).text_color(theme::fg()) })
        .child(div().font_family(theme::ICONS).text_size(px(10.)).child(glyph.to_string()))
}

static LOGO: std::sync::LazyLock<std::sync::Arc<gpui::Image>> =
    std::sync::LazyLock::new(|| std::sync::Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, include_bytes!("../../assets/logo_96.png").to_vec())));

const ROW: f32 = 36.;
const GAP: f32 = 4.;
const DIVIDER: f32 = 13.;

fn nav_y(i: usize) -> f32 {
    i as f32 * (ROW + GAP) + if i >= 4 { DIVIDER + GAP } else { 0. }
}

impl Dashboard {
    fn titlebar(&self, live: &Live, window: &Window) -> Div {
        let max_glyph = if window.is_maximized() { glyph::RESTORE } else { glyph::MAX };
        let capsule = surface(Material::control(), px(13.))
            .flex()
            .items_center()
            .gap(px(7.))
            .h(px(26.))
            .px(px(11.))
            .text_size(text::CAPTION)
            .font_weight(FontWeight::SEMIBOLD)
            .whitespace_nowrap()
            .child(dot(live.status_tone, 7.))
            .child(live.status.clone());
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
                    .pl(px(18.))
                    .window_control_area(WindowControlArea::Drag)
                    .child(gpui::img(LOGO.clone()).flex_none().size(px(22.)))
                    .child(div().text_size(text::HEADLINE).font_weight(FontWeight::SEMIBOLD).child("NetSight")),
            )
            .child(div().flex().items_center().h_full().pr(px(12.)).window_control_area(WindowControlArea::Drag).child(capsule))
            .child(caption_button("min", glyph::MIN, WindowControlArea::Min, false))
            .child(caption_button("max", max_glyph, WindowControlArea::Max, false))
            .child(caption_button("close", glyph::CLOSE, WindowControlArea::Close, true))
    }

    fn badge(&self, page: Page, live: &Live) -> Option<u32> {
        match page {
            Page::Phone if !live.phone_missing() => Some(sinr_tone(live.signal().sinr)),
            Page::Game if live.game().active => Some(color::GREEN),
            _ => None,
        }
    }

    fn sidebar(&self, live: &Live, rail: bool, cx: &mut Context<Self>) -> Div {
        let y = self.glide("nav", nav_y(self.page.index()));
        let mut nav = div().relative().flex().flex_col().gap(px(GAP)).child(surface(Material::control(), px(ROW / 2.)).absolute().top(px(y)).left_0().w_full().h(px(ROW)));
        for (i, page) in Page::ALL.into_iter().enumerate() {
            if i == 4 {
                nav = nav.child(div().flex().items_center().h(px(DIVIDER)).px(px(12.)).child(div().flex_1().h(px(1.)).bg(theme::white(0.08))));
            }
            let on = self.page == page;
            let badge = self.badge(page, live);
            nav = nav.child(
                div()
                    .id(page.label())
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .h(px(ROW))
                    .when(rail, |d| d.justify_center())
                    .when(!rail, |d| d.px(px(12.)))
                    .rounded(px(ROW / 2.))
                    .cursor_pointer()
                    .text_size(text::BODY)
                    .font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                    .text_color(if on { theme::fg() } else { theme::secondary() })
                    .when(!on, |d| d.hover(|s| s.bg(theme::white(0.05)).text_color(theme::fg())).active(|s| s.bg(theme::white(0.09))))
                    .child(icon(page.glyph(), px(16.), if on { theme::tone(color::BLUE) } else { theme::secondary() }))
                    .when(!rail, |d| d.child(div().flex_1().truncate().child(page.label())))
                    .when_some(badge, |d, tone| if rail { d.child(dot(tone, 7.).absolute().top(px(7.)).right(px(9.))) } else { d.child(dot(tone, 7.)) })
                    .on_click(cx.listener(move |this, _, _, cx| this.go(page, cx))),
            );
        }
        let readout = |g: char, tone: u32, v: f64| {
            div().flex().items_center().gap(px(8.)).text_size(text::CAPTION).text_color(theme::secondary()).child(icon(g, px(11.), theme::tone(tone))).child(fmt::rate(v))
        };
        surface(Material::glass(), radius::PANEL)
            .flex()
            .flex_col()
            .flex_none()
            .w(px(if rail { 64. } else { 200. }))
            .h_full()
            .p(px(10.))
            .child(nav)
            .child(div().flex_1())
            .when(!rail && !live.stale, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .px(px(12.))
                        .pb(px(8.))
                        .child(readout(glyph::DOWN, color::BLUE, live.f("pc_down_bps")))
                        .child(readout(glyph::UP, color::VIOLET, live.f("pc_up_bps"))),
                )
            })
    }
}

impl Render for Dashboard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.glides.borrow_mut().step();
        let empty = Value::Null;
        let live = Live::new(&self.live, &empty);
        let rail = window.viewport_size().width < px(900.);
        let titlebar = self.titlebar(&live, window);
        let sidebar = self.sidebar(&live, rail, cx);
        let (heading, subtitle, trailing) = pages::header(self, &live, cx);
        let page: AnyElement = match self.page {
            Page::Now => pages::now(self, &live, cx),
            Page::Phone => pages::phone(self, &live),
            Page::History => pages::history(self, cx),
            Page::Game => pages::game(self, &live, cx),
            Page::Settings => settings::page(self, &live, cx),
        };
        let rise = motion::rise();
        let body = div()
            .relative()
            .flex()
            .flex_col()
            .gap(px(16.))
            .px(px(24.))
            .pt(px(10.))
            .pb(px(24.))
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap(px(16.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.))
                            .child(div().text_size(text::TITLE).line_height(px(32.)).font_weight(FontWeight::SEMIBOLD).child(heading))
                            .child(div().text_size(text::BODY).text_color(theme::secondary()).truncate().child(subtitle)),
                    )
                    .children(trailing),
            )
            .child(page)
            .with_animation(("page", self.turns), motion::enter(), move |el, t| el.opacity(t).top(px((1.0 - t) * rise)));
        let shell = if access().opaque { 1.0 } else { 0.50 };
        let content = div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(slim_scroll("page", &self.scroll, body));
        if self.glides.borrow().moving() {
            window.request_animation_frame();
        }
        let main = div()
            .id("main")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| this.key(e, cx)))
            .flex()
            .flex_1()
            .min_h_0()
            .child(div().flex_none().h_full().pl(px(10.)).pb(px(10.)).child(sidebar))
            .child(content);
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::hex(color::SHELL, shell))
            .font_family(theme::SANS)
            .text_color(theme::fg())
            .child(titlebar)
            .child(main)
    }
}

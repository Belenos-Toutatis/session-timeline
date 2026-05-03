use crate::csv_export;
use crate::desktop;
use crate::i18n::{Lang, Strings};
use crate::journal;
use crate::model::{fmt_duration, Event, EventKind, Segment, SegmentState, Track};
use crate::prefs::Prefs;
use crate::timeline;
use crate::tracker::{self, TrackerStatus};
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, TimeZone, Timelike, Weekday};
use eframe::egui::{self, Align, Align2, Color32, FontId, Key, Layout, Pos2, Rect, RichText, Stroke, Vec2, ViewportCommand};
use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver};
use std::thread;

// ===== Layout / palette =====
const LABEL_W: f32   = 150.0;
const TRACK_H: f32   = 46.0;
const TRACK_GAP: f32 = 36.0;
const AXIS_H: f32    = 44.0;
const STATS_W: f32   = 300.0;
const MIN_TICK_PX: f32 = 36.0;
const NICE_STEPS_H: &[i64] = &[1, 2, 3, 6, 12, 24, 48, 72, 168, 336, 720, 2160];

const BG: Color32       = Color32::from_rgb(15, 17, 21);
const PANEL: Color32    = Color32::from_rgb(24, 27, 34);
const PANEL2: Color32   = Color32::from_rgb(32, 36, 45);
const BORDER: Color32   = Color32::from_rgb(42, 47, 58);
const BORDER_DIM: Color32 = Color32::from_rgb(28, 32, 41);
const TEXT: Color32     = Color32::from_rgb(230, 232, 238);
const TEXT_DIM: Color32 = Color32::from_rgb(138, 147, 166);
const ACCENT: Color32   = Color32::from_rgb(106, 160, 255);

const ROUND: f32 = 8.0;

pub struct App {
    from_date: NaiveDate,
    to_date: NaiveDate,
    last_loaded_dates: Option<(NaiveDate, NaiveDate)>,

    events: Vec<Event>,
    segments: Vec<Segment>,
    boots: Vec<(DateTime<Local>, DateTime<Local>)>,

    px_per_hour: f32,
    pan_offset: f32,
    fit_pending: bool,

    status_msg: String,
    loading: bool,
    rx: Option<Receiver<LoadResult>>,

    tracker_status: TrackerStatus,
    tracker_enabled: bool,
    desktop_installed: bool,
    show_install_dialog: bool,
    show_logs_window: bool,
    show_lang_dialog: bool,
    daemon_logs: String,
    deps: tracker::Deps,

    action_pending: Option<ActionKind>,
    action_rx: Option<Receiver<ActionResult>>,

    is_fullscreen: bool,
    is_maximized: bool,

    lang: Lang,
}

impl App {
    /// Raccourci vers les chaînes traduites.
    fn t(&self) -> &'static Strings { self.lang.t() }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActionKind {
    DaemonStart, DaemonStop, DaemonRestart,
    DaemonEnable, DaemonDisable,
    DaemonInstall, DaemonUninstall,
    DesktopInstall, DesktopUninstall,
    InstallPkg(&'static str),
}

impl ActionKind {
    fn label(&self, t: &Strings) -> String {
        match self {
            ActionKind::DaemonStart => t.act_d_start.into(),
            ActionKind::DaemonStop => t.act_d_stop.into(),
            ActionKind::DaemonRestart => t.act_d_restart.into(),
            ActionKind::DaemonEnable => t.act_d_enable.into(),
            ActionKind::DaemonDisable => t.act_d_disable.into(),
            ActionKind::DaemonInstall => t.act_d_install.into(),
            ActionKind::DaemonUninstall => t.act_d_uninstall.into(),
            ActionKind::DesktopInstall => t.act_desk_install.into(),
            ActionKind::DesktopUninstall => t.act_desk_uninstall.into(),
            ActionKind::InstallPkg(pkg) => t.act_pkg_install.replace("{}", pkg),
        }
    }
}

struct ActionResult { msg: String }
struct LoadResult {
    events: Vec<Event>,
    boots: Vec<(DateTime<Local>, DateTime<Local>)>,
    segments: Vec<Segment>,
    msg: String,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // Charge DejaVu (latin/grec/cyrillique) en base + Noto pour les autres scripts.
        // Tout est best-effort : si une police manque, on saute.
        let mut fonts = egui::FontDefinitions::default();
        let load = |fonts: &mut egui::FontDefinitions, key: &'static str, path: &str| {
            if let Ok(bytes) = std::fs::read(path) {
                fonts.font_data.insert(key.into(),
                    egui::FontData::from_owned(bytes).into());
                if let Some(v) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                    v.push(key.into());
                }
                if let Some(v) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
                    v.push(key.into());
                }
            }
        };
        // Base latine — placée AU DÉBUT (priorité)
        if let Ok(bytes) = std::fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf") {
            fonts.font_data.insert("dejavu_sans".into(),
                egui::FontData::from_owned(bytes).into());
            if let Some(v) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                v.insert(0, "dejavu_sans".into());
            }
        }
        if let Ok(bytes) = std::fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf") {
            fonts.font_data.insert("dejavu_mono".into(),
                egui::FontData::from_owned(bytes).into());
            if let Some(v) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
                v.insert(0, "dejavu_mono".into());
            }
        }
        // Scripts additionnels — fallback à la fin
        load(&mut fonts, "noto_cjk",        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc");
        load(&mut fonts, "noto_arabic",     "/usr/share/fonts/truetype/noto/NotoSansArabic-Regular.ttf");
        load(&mut fonts, "noto_hebrew",     "/usr/share/fonts/truetype/noto/NotoSansHebrew-Regular.ttf");
        load(&mut fonts, "noto_thai",       "/usr/share/fonts/truetype/noto/NotoSansThai-Regular.ttf");
        load(&mut fonts, "noto_devanagari", "/usr/share/fonts/truetype/noto/NotoSansDevanagari-Regular.ttf");
        load(&mut fonts, "noto_sinhala",    "/usr/share/fonts/truetype/noto/NotoSansSinhala-Regular.ttf");
        cc.egui_ctx.set_fonts(fonts);

        // Style global : boutons un peu plus arrondis + couleurs sombres
        let mut style = (*cc.egui_ctx.style()).clone();
        let r = egui::Rounding::same(ROUND);
        style.visuals.widgets.noninteractive.rounding = r;
        style.visuals.widgets.inactive.rounding = r;
        style.visuals.widgets.hovered.rounding = r;
        style.visuals.widgets.active.rounding = r;
        style.visuals.widgets.open.rounding = r;
        style.visuals.menu_rounding = r;
        style.visuals.window_rounding = r;
        style.spacing.button_padding = Vec2::new(10.0, 5.0);
        cc.egui_ctx.set_style(style);

        let prefs = Prefs::load();
        let today = Local::now().date_naive();
        let from = prefs.from_date.unwrap_or(today - Duration::days(1));
        let to = prefs.to_date.unwrap_or(today);
        let lang = prefs.lang.unwrap_or_else(Lang::from_system);

        let tracker_status = tracker::status();
        let mut app = Self {
            from_date: from, to_date: to,
            last_loaded_dates: None,
            events: Vec::new(), segments: Vec::new(), boots: Vec::new(),
            px_per_hour: 80.0, pan_offset: 0.0, fit_pending: true,
            status_msg: lang.t().msg_ready.into(),
            loading: false, rx: None,
            tracker_enabled: tracker::is_enabled(),
            desktop_installed: desktop::is_installed(),
            show_install_dialog: matches!(tracker_status, TrackerStatus::NotInstalled),
            show_logs_window: false, show_lang_dialog: false, daemon_logs: String::new(),
            deps: tracker::Deps::check(),
            tracker_status,
            action_pending: None, action_rx: None,
            is_fullscreen: false, is_maximized: false,
            lang,
        };
        app.start_load();
        app
    }

    fn from_dt(&self) -> DateTime<Local> {
        let naive = self.from_date.and_hms_opt(0, 0, 0)
            .unwrap_or_else(|| self.from_date.and_hms_opt(0, 0, 1)
                .expect("00:00:00 ou 00:00:01 doit exister sur toute date"));
        Local.from_local_datetime(&naive).single().unwrap_or_else(Local::now)
    }
    fn to_dt(&self) -> DateTime<Local> {
        let naive = self.to_date.and_hms_opt(23, 59, 59)
            .unwrap_or_else(|| self.to_date.and_hms_opt(23, 59, 0)
                .expect("23:59:59 ou 23:59:00 doit exister sur toute date"));
        Local.from_local_datetime(&naive).single().unwrap_or_else(Local::now)
    }
    fn effective_to_dt(&self) -> DateTime<Local> { self.to_dt().min(Local::now()) }
    fn total_hours(&self) -> f32 {
        ((self.to_dt() - self.from_dt()).num_seconds() as f32 / 3600.0).max(0.001)
    }

    fn start_load(&mut self) {
        let from = self.from_dt();
        let to = self.effective_to_dt();
        if from >= to {
            self.status_msg = self.t().msg_invalid_range.into();
            return;
        }
        self.loading = true;
        self.status_msg = self.t().msg_loading.into();
        self.last_loaded_dates = Some((self.from_date, self.to_date));
        let (tx, rx) = mpsc::channel::<LoadResult>();
        self.rx = Some(rx);
        thread::spawn(move || {
            let res = (|| -> anyhow::Result<LoadResult> {
                let boots = journal::list_boots(from, to)?;
                let events = journal::fetch_all_events(from, to)?;
                let prior = journal::find_open_sessions_at(from);
                let segments = timeline::build_segments(&events, &boots, &prior, from, to);
                let msg = format!("{} événements · {} boots", events.len(), boots.len());
                Ok(LoadResult { events, boots, segments, msg })
            })();
            let _ = tx.send(match res {
                Ok(r) => r,
                Err(e) => LoadResult { events: vec![], boots: vec![], segments: vec![], msg: format!("Erreur : {e}") },
            });
        });
    }

    fn poll_load(&mut self) {
        if let Some(rx) = &self.rx {
            if let Ok(r) = rx.try_recv() {
                self.events = r.events;
                self.boots = r.boots;
                self.segments = r.segments;
                self.status_msg = r.msg;
                self.loading = false;
                self.rx = None;
            }
        }
    }
    fn poll_action(&mut self) {
        if let Some(rx) = &self.action_rx {
            if let Ok(r) = rx.try_recv() {
                self.status_msg = r.msg;
                self.action_pending = None;
                self.action_rx = None;
                self.refresh_states();
            }
        }
    }
    fn refresh_states(&mut self) {
        self.tracker_status = tracker::status();
        self.tracker_enabled = tracker::is_enabled();
        self.desktop_installed = desktop::is_installed();
        self.deps = tracker::Deps::check();
    }
    fn save_prefs(&self) {
        Prefs {
            from_date: Some(self.from_date),
            to_date: Some(self.to_date),
            lang: Some(self.lang),
        }.save();
    }

    fn spawn_action(&mut self, action: ActionKind) {
        let t = self.t();
        self.action_pending = Some(action);
        self.status_msg = t.action_in_progress.replace("{}", &action.label(t));
        let (tx, rx) = mpsc::channel::<ActionResult>();
        self.action_rx = Some(rx);
        let lang = self.lang;
        thread::spawn(move || {
            let res = match action {
                ActionKind::DaemonStart       => tracker::start_daemon(),
                ActionKind::DaemonStop        => tracker::stop_daemon(),
                ActionKind::DaemonRestart     => tracker::restart_daemon(),
                ActionKind::DaemonEnable      => tracker::enable_daemon(),
                ActionKind::DaemonDisable     => tracker::disable_daemon(),
                ActionKind::DaemonInstall     => tracker::install(),
                ActionKind::DaemonUninstall   => tracker::uninstall(),
                ActionKind::DesktopInstall    => desktop::install(),
                ActionKind::DesktopUninstall  => desktop::uninstall(),
                ActionKind::InstallPkg(pkg)   => tracker::install_apt_package(pkg),
            };
            let t = lang.t();
            let msg = match res {
                Ok(()) => format!("✓ {}", action.label(t)),
                Err(e) => format!("✗ {} : {}", action.label(t), e),
            };
            let _ = tx.send(ActionResult { msg });
        });
    }

    fn fit_view(&mut self, screen_w: f32) {
        let avail = (screen_w - LABEL_W - STATS_W - 60.0).max(200.0);
        let h = self.total_hours();
        if h > 0.0 {
            self.px_per_hour = (avail / h).max(0.01);
            self.pan_offset = 0.0;
        }
    }
    fn min_zoom(&self, visible_w: f32) -> f32 {
        let h = self.total_hours();
        if h > 0.0 { (visible_w / h).max(0.001) } else { 0.001 }
    }
    fn do_export(&mut self) {
        let t = self.t();
        if self.events.is_empty() {
            self.status_msg = t.msg_export_empty.into();
            return;
        }
        let file = format!("session-events-{}_au_{}.csv", self.from_date, self.to_date);
        if let Some(p) = rfd::FileDialog::new().set_file_name(&file).add_filter("CSV", &["csv"]).save_file() {
            match csv_export::export_events(&p, &self.events) {
                Ok(()) => self.status_msg = t.msg_export_ok.replace("{}", &p.display().to_string()),
                Err(e) => self.status_msg = t.msg_export_err.replace("{}", &e.to_string()),
            }
        }
    }
    fn scroll_to_now(&mut self, screen_w: f32) {
        let now = Local::now();
        let from = self.from_dt();
        let to = self.to_dt();
        if now < from || now > to { return; }
        let visible_w = (screen_w - LABEL_W - STATS_W - 60.0).max(200.0);
        let total_w = self.total_hours() * self.px_per_hour;
        let now_x = (now - from).num_seconds() as f32 / 3600.0 * self.px_per_hour;
        let target = now_x - visible_w / 2.0;
        self.pan_offset = target.clamp(0.0, (total_w - visible_w).max(0.0));
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_load();
        self.poll_action();
        if self.loading || self.action_pending.is_some() { ctx.request_repaint(); }

        if self.last_loaded_dates != Some((self.from_date, self.to_date)) && !self.loading {
            self.start_load();
            self.save_prefs();
            self.fit_pending = true;
        }

        // Raccourcis
        let pressed_reload = ctx.input(|i| i.modifiers.ctrl && i.key_pressed(Key::R));
        let pressed_export = ctx.input(|i| i.modifiers.ctrl && i.key_pressed(Key::E));
        let pressed_fit    = ctx.input(|i| i.key_pressed(Key::Num0));
        let pressed_full   = ctx.input(|i| i.key_pressed(Key::F11));
        let pressed_max    = ctx.input(|i| i.modifiers.ctrl && i.key_pressed(Key::M));
        if pressed_reload && !self.loading { self.start_load(); }
        if pressed_export { self.do_export(); }
        if pressed_fit    { self.fit_view(ctx.screen_rect().width()); }
        if pressed_full {
            self.is_fullscreen = !self.is_fullscreen;
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.is_fullscreen));
        }
        if pressed_max {
            self.is_maximized = !self.is_maximized;
            ctx.send_viewport_cmd(ViewportCommand::Maximized(self.is_maximized));
        }

        self.draw_install_dialog(ctx);
        self.draw_logs_window(ctx);
        self.draw_lang_dialog(ctx);
        self.draw_top_panel(ctx);
        self.draw_bottom_panel(ctx);
        self.draw_stats_panel(ctx);

        egui::CentralPanel::default().show(ctx, |ui| {
            self.draw_timeline(ui);
        });
    }
}

// ===== Panels =====

impl App {
    fn draw_top_panel(&mut self, ctx: &egui::Context) {
        let t = self.t();
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.menu_button(t.menu_file, |ui| {
                    if ui.button(t.menu_load_now).clicked() { self.start_load(); ui.close_menu(); }
                    if ui.button(t.menu_export_csv).clicked() { self.do_export(); ui.close_menu(); }
                    ui.separator();
                    if ui.button(t.menu_quit).clicked() { std::process::exit(0); }
                });
                ui.menu_button(t.menu_view, |ui| {
                    if ui.button(t.menu_fit).clicked() {
                        self.fit_view(ctx.screen_rect().width());
                        ui.close_menu();
                    }
                    if ui.button(t.menu_go_now).clicked() {
                        self.scroll_to_now(ctx.screen_rect().width());
                        ui.close_menu();
                    }
                    let fs = if self.is_fullscreen { t.menu_exit_fs } else { t.menu_fullscreen };
                    if ui.button(fs).clicked() {
                        self.is_fullscreen = !self.is_fullscreen;
                        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.is_fullscreen));
                        ui.close_menu();
                    }
                    let mx = if self.is_maximized { t.menu_restore } else { t.menu_maximize };
                    if ui.button(mx).clicked() {
                        self.is_maximized = !self.is_maximized;
                        ctx.send_viewport_cmd(ViewportCommand::Maximized(self.is_maximized));
                        ui.close_menu();
                    }
                });
                ui.menu_button(t.menu_tools, |ui| { self.draw_outils_menu(ui); });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (dot_color, txt_str) = match self.tracker_status {
                        TrackerStatus::InstalledRunning => {
                            let suffix = if self.tracker_enabled { "" } else { t.daemon_manual };
                            (Color32::from_rgb(34,197,94), format!("{}{}", t.daemon_active, suffix))
                        }
                        TrackerStatus::InstalledStopped => (Color32::from_rgb(251,191,36), t.daemon_stopped.into()),
                        TrackerStatus::NotInstalled => (Color32::from_rgb(239,68,68), t.daemon_absent.into()),
                    };
                    ui.label(RichText::new(txt_str).color(TEXT_DIM));
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), egui::Sense::hover());
                    ui.painter().circle_filled(rect.center(), 4.0, dot_color);
                    ui.add_space(8.0);
                    if let Some(action) = self.action_pending {
                        ui.separator();
                        ui.colored_label(ACCENT, format!("⏳ {}…", action.label(t)));
                    }
                });
            });

            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(t.label_from);
                ui.add(egui_extras::DatePickerButton::new(&mut self.from_date).id_salt("from"));
                ui.label(t.label_to);
                ui.add(egui_extras::DatePickerButton::new(&mut self.to_date).id_salt("to"));
                ui.separator();
                if ui.button(t.btn_yesterday).clicked() {
                    let d = Local::now().date_naive();
                    self.from_date = d - Duration::days(1); self.to_date = d;
                }
                if ui.button(t.btn_7days).clicked() {
                    let d = Local::now().date_naive();
                    self.from_date = d - Duration::days(7); self.to_date = d;
                }
                if ui.button(t.btn_30days).clicked() {
                    let d = Local::now().date_naive();
                    self.from_date = d - Duration::days(30); self.to_date = d;
                }
                if ui.button(t.btn_1year).clicked() {
                    let d = Local::now().date_naive();
                    self.from_date = d - Duration::days(365); self.to_date = d;
                }
                ui.separator();
                if ui.button(t.btn_fit).clicked() { self.fit_view(ctx.screen_rect().width()); }
                if ui.button(t.btn_now).clicked() { self.scroll_to_now(ctx.screen_rect().width()); }
            });
            ui.add_space(2.0);
            ui.label(RichText::new(t.hint_zoom_pan).small().color(TEXT_DIM));
            ui.add_space(2.0);
        });
    }

    fn draw_bottom_panel(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status_msg);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(format!("Zoom: {:.0} px/h", self.px_per_hour));
                });
            });
        });
    }

    fn draw_stats_panel(&mut self, ctx: &egui::Context) {
        let t = self.t();
        egui::SidePanel::right("stats").exact_width(STATS_W).resizable(false).show(ctx, |ui| {
            ui.heading(t.stats_title);
            ui.separator();

            let from = self.from_dt();
            let to = self.to_dt();
            let eff = self.effective_to_dt();
            let total = (eff - from).max(Duration::zero());
            ui.label(RichText::new(t.stats_period).strong());
            ui.label(t.stats_period_from.replace("{}", &from.format("%Y-%m-%d %H:%M").to_string()));
            ui.label(t.stats_period_to.replace("{}", &to.format("%Y-%m-%d %H:%M").to_string()));
            if eff < to {
                ui.label(RichText::new(t.stats_until_now.replace("{}", &eff.format("%H:%M:%S").to_string()))
                    .small().color(TEXT_DIM));
            }
            ui.label(t.stats_total_dur.replace("{}", &fmt_duration(total)));
            ui.add_space(8.0);

            let buckets = self.compute_bucket_durations();
            let total_secs = total.num_seconds().max(1) as f64;

            ui.label(RichText::new(t.stats_dur_per_state).strong());
            ui.add_space(2.0);
            for (label, dur, color) in &buckets {
                if dur.num_seconds() == 0 { continue; }
                let pct = dur.num_seconds() as f64 / total_secs * 100.0;
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 2.0, *color);
                    ui.label(format!("{} — {} ({:.1} %)", label, fmt_duration(*dur), pct));
                });
            }
            ui.add_space(8.0);

            let n_boots = self.boots.len();
            let n_logins = self.events.iter().filter(|e| matches!(e.kind, EventKind::SessionOpen)).count();
            let n_locks = self.events.iter().filter(|e| matches!(e.kind, EventKind::SessionLock)).count();
            let n_sleeps = self.events.iter().filter(|e| matches!(e.kind, EventKind::ScreenSleep)).count();
            ui.label(RichText::new(t.stats_counters).strong());
            ui.label(t.stats_boots.replace("{}", &n_boots.to_string()));
            ui.label(t.stats_logins.replace("{}", &n_logins.to_string()));
            ui.label(t.stats_locks.replace("{}", &n_locks.to_string()));
            ui.label(t.stats_screen_sleeps.replace("{}", &n_sleeps.to_string()));
        });
    }

    fn compute_bucket_durations(&self) -> Vec<(String, Duration, Color32)> {
        let t = self.t();
        let mut map: HashMap<String, (Duration, Color32, u8)> = HashMap::new();
        let add = |label: String, dur: Duration, color: Color32, order: u8, map: &mut HashMap<String, (Duration, Color32, u8)>| {
            let entry = map.entry(label).or_insert((Duration::zero(), color, order));
            entry.0 = entry.0 + dur;
        };
        for s in &self.segments {
            let d = s.end - s.start;
            match &s.state {
                SegmentState::PowerOn         => add(t.state_on.into(), d, s.state.color(), 0, &mut map),
                SegmentState::PowerOff        => add(t.state_off_reboot.into(), d, s.state.color(), 1, &mut map),
                SegmentState::SessionOpen(u)  => add(format!("{} {}", t.state_session_word, u), d, s.state.color(), 2, &mut map),
                SegmentState::SessionLocked(u)=> add(format!("{} {}{}", t.state_session_word, u, t.state_locked_suf), d, s.state.color(), 3, &mut map),
                SegmentState::SessionClosed   => add(t.state_no_session.into(), d, s.state.color(), 4, &mut map),
                SegmentState::ScreenOn        => add(t.state_screen_active.into(), d, s.state.color(), 5, &mut map),
                SegmentState::ScreenOff       => add(t.state_screen_sleep.into(), d, s.state.color(), 6, &mut map),
                SegmentState::Unknown         => add(t.state_unknown.into(), d, s.state.color(), 7, &mut map),
            }
        }
        let mut v: Vec<(String, Duration, Color32, u8)> =
            map.into_iter().map(|(k, (d, c, o))| (k, d, c, o)).collect();
        v.sort_by(|a, b| a.3.cmp(&b.3).then_with(|| a.0.cmp(&b.0)));
        v.into_iter().map(|(k, d, c, _)| (k, d, c)).collect()
    }

    // ===== Outils menu =====
    fn draw_outils_menu(&mut self, ui: &mut egui::Ui) {
        let t = self.t();
        let busy = self.action_pending.is_some();
        let installed = !matches!(self.tracker_status, TrackerStatus::NotInstalled);
        let running = matches!(self.tracker_status, TrackerStatus::InstalledRunning);

        ui.label(RichText::new(t.tools_daemon).strong().color(Color32::from_rgb(106,160,255)));
        ui.separator();
        ui.indent("daemon-actions", |ui| {
            ui.add_enabled_ui(!busy, |ui| {
                if !installed {
                    if ui.button(t.tools_install_d).clicked() {
                        self.spawn_action(ActionKind::DaemonInstall); ui.close_menu();
                    }
                } else {
                    ui.add_enabled_ui(!running, |ui| {
                        if ui.button(t.tools_start_d).clicked() { self.spawn_action(ActionKind::DaemonStart); ui.close_menu(); }
                    });
                    ui.add_enabled_ui(running, |ui| {
                        if ui.button(t.tools_stop_d).clicked() { self.spawn_action(ActionKind::DaemonStop); ui.close_menu(); }
                    });
                    if ui.button(t.tools_restart_d).clicked() { self.spawn_action(ActionKind::DaemonRestart); ui.close_menu(); }
                    ui.add_space(4.0);
                    let mut auto = self.tracker_enabled;
                    if ui.checkbox(&mut auto, t.tools_autostart).clicked() {
                        self.spawn_action(if auto { ActionKind::DaemonEnable } else { ActionKind::DaemonDisable });
                        ui.close_menu();
                    }
                    ui.add_space(4.0);
                    if ui.button(t.tools_view_logs).clicked() {
                        self.daemon_logs = tracker::last_logs(100).unwrap_or_else(|e| format!("Error: {e}"));
                        self.show_logs_window = true;
                        ui.close_menu();
                    }
                    if ui.button(t.tools_uninstall_d).clicked() { self.spawn_action(ActionKind::DaemonUninstall); ui.close_menu(); }
                }
            });
        });

        ui.add_space(8.0);
        ui.label(RichText::new(t.tools_desktop).strong().color(Color32::from_rgb(106,160,255)));
        ui.separator();
        ui.indent("desktop-actions", |ui| {
            let status = if self.desktop_installed { t.tools_registered } else { t.tools_not_registered };
            let status_color = if self.desktop_installed { Color32::from_rgb(34,197,94) } else { Color32::from_rgb(251,191,36) };
            ui.colored_label(status_color, status);
            ui.add_enabled_ui(!busy, |ui| {
                if !self.desktop_installed {
                    if ui.button(t.tools_register).clicked() { self.spawn_action(ActionKind::DesktopInstall); ui.close_menu(); }
                } else {
                    if ui.button(t.tools_unregister).clicked() { self.spawn_action(ActionKind::DesktopUninstall); ui.close_menu(); }
                }
            });
        });

        ui.add_space(8.0);
        ui.label(RichText::new(t.tools_deps).strong().color(Color32::from_rgb(106,160,255)));
        ui.separator();
        ui.indent("deps", |ui| {
            let deps: [(&str, bool, bool, Option<&'static str>); 4] = [
                ("dbus-monitor",     self.deps.dbus_monitor, false, Some("dbus")),
                ("systemd-cat",      self.deps.systemd_cat,  false, Some("systemd")),
                ("journalctl",       self.deps.journalctl,   false, Some("systemd")),
                ("openrazer-daemon", self.deps.openrazer,    true,  None),
            ];
            for (name, ok, optional, pkg) in deps {
                ui.horizontal(|ui| {
                    let mark = if ok { "✓" } else if optional { "·" } else { "✗" };
                    let color = if ok { Color32::from_rgb(34,197,94) }
                        else if optional { Color32::from_rgb(138,147,166) }
                        else { Color32::from_rgb(239,68,68) };
                    let suffix = if optional { t.tools_optional } else { "" };
                    ui.colored_label(color, format!("{} {}{}", mark, name, suffix));
                    if !ok && !optional {
                        if let Some(pkg) = pkg {
                            ui.add_enabled_ui(!busy, |ui| {
                                if ui.button(t.tools_install_pkg).clicked() {
                                    self.spawn_action(ActionKind::InstallPkg(pkg));
                                    ui.close_menu();
                                }
                            });
                        }
                    }
                });
            }
            ui.add_space(4.0);
            if ui.button(t.tools_recheck).clicked() { self.deps = tracker::Deps::check(); }
        });

        ui.add_space(8.0);
        ui.label(RichText::new(t.tools_lang).strong().color(Color32::from_rgb(106,160,255)));
        ui.separator();
        ui.indent("lang", |ui| {
            // Bouton unique : ouvre une fenêtre avec liste déroulante.
            let label = format!("  {}  {}  ▾", self.lang.flag(), self.lang.native_name());
            if ui.button(label).clicked() {
                self.show_lang_dialog = true;
                ui.close_menu();
            }
        });
    }

    fn draw_lang_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_lang_dialog { return; }
        let t = self.t();
        let mut open = true;
        let title = format!("{} ▾", t.tools_lang);
        egui::Window::new(title)
            .open(&mut open)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.add_space(4.0);

                let current = self.lang;
                let selected_text = format!("{}  {}", current.flag(), current.native_name());

                egui::ComboBox::from_id_salt("lang_combo")
                    .width(280.0)
                    .selected_text(selected_text)
                    .show_ui(ui, |ui| {
                        for (gi, group) in Lang::all_grouped().iter().enumerate() {
                            if gi > 0 { ui.separator(); }
                            ui.label(RichText::new(group.label).small().color(TEXT_DIM));
                            for &lang in group.langs {
                                let warn = if lang.is_regional_approximation() { "  ⚠" } else { "" };
                                let label = format!("{}  {}{}", lang.flag(), lang.native_name(), warn);
                                if ui.selectable_value(&mut self.lang, lang, label).clicked() {
                                    self.save_prefs();
                                }
                            }
                        }
                    });

                ui.add_space(8.0);
                if self.lang.is_regional_approximation() {
                    ui.colored_label(Color32::from_rgb(251,191,36),
                        RichText::new(format!("⚠ {}", t.regional_warn)).small());
                    ui.add_space(4.0);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("OK").clicked() { self.show_lang_dialog = false; }
                });
            });
        if !open { self.show_lang_dialog = false; }
    }

    fn draw_install_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_install_dialog { return; }
        let t = self.t();
        let busy = self.action_pending.is_some();
        egui::Window::new(t.dlg_title)
            .collapsible(false).resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(t.dlg_l1);
                ui.label(t.dlg_l2);
                ui.add_space(6.0);
                if !self.deps.all_ok() {
                    ui.colored_label(Color32::from_rgb(251,191,36), t.dlg_dep_warn);
                    ui.add_space(4.0);
                }
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(!busy, |ui| {
                        if ui.button(t.dlg_install_now).clicked() {
                            self.spawn_action(ActionKind::DaemonInstall);
                            self.show_install_dialog = false;
                        }
                    });
                    if ui.button(t.dlg_later).clicked() { self.show_install_dialog = false; }
                });
            });
    }

    fn draw_logs_window(&mut self, ctx: &egui::Context) {
        if !self.show_logs_window { return; }
        let t = self.t();
        let mut open = true;
        egui::Window::new(t.logs_title)
            .open(&mut open).default_size(Vec2::new(700.0, 400.0)).resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button(t.logs_refresh).clicked() {
                        self.daemon_logs = tracker::last_logs(200).unwrap_or_else(|e| format!("Error: {e}"));
                    }
                });
                ui.separator();
                egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                    ui.add(egui::TextEdit::multiline(&mut self.daemon_logs.as_str())
                        .font(egui::TextStyle::Monospace).desired_width(f32::INFINITY));
                });
            });
        self.show_logs_window = open;
    }

    // ===== Timeline =====

    fn draw_timeline(&mut self, ui: &mut egui::Ui) {
        let avail = ui.available_size();
        let visible_w = (avail.x - LABEL_W).max(50.0);
        let (rect, response) = ui.allocate_exact_size(Vec2::new(avail.x, avail.y), egui::Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, BG);

        let from = self.from_dt();
        let to = self.to_dt();
        let eff_to = self.effective_to_dt();
        let total_w = self.total_hours() * self.px_per_hour;

        let min_zoom = self.min_zoom(visible_w);
        if self.fit_pending {
            self.fit_view(ui.ctx().screen_rect().width());
            self.fit_pending = false;
        }
        if self.px_per_hour < min_zoom { self.px_per_hour = min_zoom; }
        let max_pan = (total_w - visible_w).max(0.0);

        if response.dragged() { self.pan_offset -= response.drag_delta().x; }
        if response.hovered() {
            let scroll_y = ui.input(|i| i.raw_scroll_delta.y);
            if scroll_y.abs() > 0.5 {
                let pointer = ui.input(|i| i.pointer.hover_pos()).unwrap_or(rect.center());
                let tl_left = rect.left() + LABEL_W;
                let pointer_local = (pointer.x - tl_left + self.pan_offset).max(0.0);
                let t_at = pointer_local / self.px_per_hour;
                let factor = (scroll_y * 0.0015).exp();
                let new_zoom = (self.px_per_hour * factor).clamp(min_zoom, 2000.0);
                self.px_per_hour = new_zoom;
                let new_total_w = self.total_hours() * self.px_per_hour;
                let new_max_pan = (new_total_w - visible_w).max(0.0);
                let new_pl = t_at * self.px_per_hour;
                self.pan_offset = (new_pl - (pointer.x - tl_left)).clamp(0.0, new_max_pan);
            }
        }
        self.pan_offset = self.pan_offset.clamp(0.0, max_pan);

        let tl_left = rect.left() + LABEL_W;
        let top = rect.top() + 4.0;
        let pan = self.pan_offset;
        let pxh = self.px_per_hour;
        let x_of = |t: DateTime<Local>| -> f32 {
            tl_left + (t - from).num_seconds() as f32 / 3600.0 * pxh - pan
        };

        // ===== Axe gradué propre (règle horizontale) =====
        let raw_step = (MIN_TICK_PX / pxh).max(0.5);
        let step_h = pick_nice_step(raw_step);
        let major_h = next_nice_step(step_h);

        // Axe : labels en haut / line en bas / ticks descendant vers la track
        let axis_label_y = top + 2.0;
        let axis_line_y = top + AXIS_H - 8.0;

        // Ligne d'axe horizontale (la "règle")
        painter.line_segment(
            [Pos2::new(tl_left, axis_line_y), Pos2::new(rect.right(), axis_line_y)],
            Stroke::new(1.0, BORDER),
        );

        // Itère hourly et collecte ticks
        let total_h_int = self.total_hours().ceil() as i64;
        let mut majors: Vec<(f32, String)> = Vec::new();
        let mut mids:   Vec<(f32, String)> = Vec::new();
        for h in 0..=total_h_int {
            let t = from + Duration::hours(h);
            let x = x_of(t);
            if x < tl_left - 4.0 || x > rect.right() + 4.0 { continue; }
            let level = tick_level(t, step_h, major_h);
            match level {
                TickLevel::Major => {
                    // Tick mark long
                    painter.line_segment(
                        [Pos2::new(x, axis_line_y), Pos2::new(x, axis_line_y + 8.0)],
                        Stroke::new(1.0, BORDER));
                    // Grille verticale TRÈS faible dans la zone tracks
                    painter.line_segment(
                        [Pos2::new(x, axis_line_y), Pos2::new(x, rect.bottom())],
                        Stroke::new(1.0, BORDER_DIM));
                    let text = format_tick_label(t, step_h, level);
                    if !text.is_empty() { majors.push((x, text)); }
                }
                TickLevel::Mid => {
                    painter.line_segment(
                        [Pos2::new(x, axis_line_y), Pos2::new(x, axis_line_y + 5.0)],
                        Stroke::new(1.0, BORDER));
                    let text = format_tick_label(t, step_h, level);
                    if !text.is_empty() { mids.push((x, text)); }
                }
                TickLevel::Minor => {
                    painter.line_segment(
                        [Pos2::new(x, axis_line_y), Pos2::new(x, axis_line_y + 3.0)],
                        Stroke::new(0.7, BORDER));
                }
                TickLevel::None => continue,
            };
        }

        // Place labels au-dessus, sans superposition (majeurs prioritaires)
        let font_major = FontId::proportional(11.5);
        let font_mid = FontId::monospace(11.0);
        let pad = 6.0;
        let mut placed: Vec<(f32, f32)> = Vec::new();
        for (x, text) in majors {
            let galley = painter.layout_no_wrap(text, font_major.clone(), TEXT);
            let left = x - galley.size().x / 2.0;
            let right = left + galley.size().x;
            painter.galley(Pos2::new(left, axis_label_y), galley, TEXT);
            placed.push((left - pad, right + pad));
        }
        for (x, text) in mids {
            let galley = painter.layout_no_wrap(text, font_mid.clone(), TEXT_DIM);
            let left = x - galley.size().x / 2.0;
            let right = left + galley.size().x;
            let conflict = placed.iter().any(|(l, r)| !(right < *l || left > *r));
            if !conflict {
                painter.galley(Pos2::new(left, axis_label_y), galley, TEXT_DIM);
                placed.push((left - pad, right + pad));
            }
        }

        // ===== Pistes =====
        let t = self.t();
        let tracks = [
            (Track::Power, t.track_power_label, t.track_power_sub),
            (Track::Session, t.track_session_label, t.track_session_sub),
            (Track::Screen, t.track_screen_label, t.track_screen_sub),
        ];
        let track_y_start = axis_line_y + 24.0;
        let hover_pos = response.hover_pos();
        let mut tooltip: Option<(SegmentState, DateTime<Local>, DateTime<Local>)> = None;

        for (i, (tr, label, sub)) in tracks.iter().enumerate() {
            let y = track_y_start + (i as f32) * (TRACK_H + TRACK_GAP);

            painter.text(Pos2::new(rect.left() + 12.0, y + TRACK_H / 2.0 - 8.0),
                Align2::LEFT_CENTER, *label, FontId::proportional(13.0), TEXT);
            painter.text(Pos2::new(rect.left() + 12.0, y + TRACK_H / 2.0 + 8.0),
                Align2::LEFT_CENTER, *sub, FontId::proportional(10.0), TEXT_DIM);

            let track_rect = Rect::from_min_max(
                Pos2::new(tl_left, y),
                Pos2::new(rect.right(), y + TRACK_H),
            );
            painter.rect_filled(track_rect, 4.0, PANEL);
            painter.rect_stroke(track_rect, 4.0, Stroke::new(1.0, BORDER));

            let clipped = ui.painter_at(track_rect.expand(30.0));

            for seg in self.segments.iter().filter(|s| s.track == *tr) {
                let sx = x_of(seg.start);
                let ex = x_of(seg.end);
                if ex < tl_left - 2.0 || sx > rect.right() + 2.0 { continue; }
                let sx_c = sx.max(tl_left);
                let ex_c = ex.min(rect.right());
                let w = (ex_c - sx_c).max(1.0);
                let r = Rect::from_min_size(Pos2::new(sx_c, y + 3.0), Vec2::new(w, TRACK_H - 6.0));

                let is_unknown = matches!(seg.state, SegmentState::Unknown);
                if is_unknown {
                    clipped.rect_filled(r, 3.0, PANEL2);
                    let mut x = r.left();
                    while x < r.right() {
                        clipped.line_segment(
                            [Pos2::new(x, r.top()), Pos2::new((x + 8.0).min(r.right()), r.bottom())],
                            Stroke::new(1.0, BORDER));
                        x += 8.0;
                    }
                } else {
                    clipped.rect_filled(r, 3.0, seg.state.color());
                }

                if w > 60.0 {
                    let txt_color = match seg.state {
                        SegmentState::PowerOff | SegmentState::SessionClosed | SegmentState::ScreenOff =>
                            Color32::from_rgba_unmultiplied(255,255,255,235),
                        _ => Color32::from_rgba_unmultiplied(0,0,0,200),
                    };
                    clipped.text(r.center(), Align2::CENTER_CENTER,
                        seg.state.label(t), FontId::proportional(11.0), txt_color);
                }

                if let Some(p) = hover_pos {
                    if r.contains(p) {
                        tooltip = Some((seg.state.clone(), seg.start, seg.end));
                    }
                }
            }

            // Marqueurs d'événements (au-dessus de la track)
            let marker_y = y - 18.0;
            for ev in self.events.iter().filter(|e| e.kind.track() == *tr) {
                let x = x_of(ev.timestamp);
                if x < tl_left - 4.0 || x > rect.right() + 4.0 { continue; }
                clipped.line_segment(
                    [Pos2::new(x, marker_y + 12.0), Pos2::new(x, y)],
                    Stroke::new(1.0, TEXT_DIM));
                let label = format!("{} · {}", ev.timestamp.format("%H:%M:%S"), ev.kind.label(t));
                let galley = clipped.layout_no_wrap(label, FontId::proportional(10.0), TEXT);
                let pad = Vec2::new(4.0, 2.0);
                let pill = Rect::from_min_size(
                    Pos2::new(x - galley.size().x / 2.0 - pad.x, marker_y - galley.size().y - pad.y),
                    galley.size() + pad * 2.0);
                clipped.rect_filled(pill, 3.0, PANEL2);
                clipped.rect_stroke(pill, 3.0, Stroke::new(1.0, BORDER));
                clipped.galley(pill.min + pad, galley, Color32::WHITE);
            }
        }

        // Voile zone future
        if eff_to < to {
            let fx = x_of(eff_to);
            let endx = x_of(to);
            if endx > tl_left {
                let veil = Rect::from_min_max(
                    Pos2::new(fx.max(tl_left), axis_line_y),
                    Pos2::new(endx.min(rect.right()), rect.bottom()),
                );
                if veil.width() > 0.0 {
                    painter.rect_filled(veil, 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 110));
                    if veil.width() > 60.0 {
                        painter.text(veil.center(), Align2::CENTER_CENTER, t.veil_future,
                            FontId::proportional(11.0), TEXT_DIM);
                    }
                }
            }
        }

        // Curseur "maintenant"
        let now = Local::now();
        if now > from && now < to {
            let nx = x_of(now);
            if nx >= tl_left && nx <= rect.right() {
                painter.line_segment(
                    [Pos2::new(nx, axis_line_y), Pos2::new(nx, rect.bottom())],
                    Stroke::new(2.0, ACCENT));
                painter.text(Pos2::new(nx + 4.0, axis_line_y + 4.0), Align2::LEFT_TOP,
                    t.now_label, FontId::proportional(10.0), ACCENT);
            }
        }

        if let Some((state, s, e)) = tooltip {
            let dur = e - s;
            egui::show_tooltip_at_pointer(ui.ctx(),
                egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("seg-tip-layer")),
                egui::Id::new("seg-tip"), |ui| {
                    ui.label(RichText::new(state.label(t)).strong());
                    ui.label(format!("{} → {}", s.format("%d/%m %H:%M:%S"), e.format("%d/%m %H:%M:%S")));
                    ui.label(t.tooltip_duration.replace("{}", &fmt_duration(dur)));
                });
        }
    }
}

// ===== Helpers ticks =====

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TickLevel { None, Minor, Mid, Major }

fn pick_nice_step(h: f32) -> i64 {
    for &n in NICE_STEPS_H { if (n as f32) >= h { return n; } }
    *NICE_STEPS_H.last().expect("NICE_STEPS_H est une constante non vide")
}
fn next_nice_step(s: i64) -> i64 {
    for &n in NICE_STEPS_H { if n > s { return n; } }
    s
}
fn is_aligned(t: DateTime<Local>, step_h: i64) -> bool {
    if t.minute() != 0 || t.second() != 0 { return false; }
    if step_h <= 24 { (t.hour() as i64) % step_h == 0 }
    else if step_h == 48 || step_h == 72 {
        if t.hour() != 0 { return false; }
        let d = t.date_naive().num_days_from_ce() as i64;
        d % (step_h / 24) == 0
    }
    else if step_h == 168 { t.weekday() == Weekday::Mon && t.hour() == 0 }
    else if step_h == 336 {
        if !(t.weekday() == Weekday::Mon && t.hour() == 0) { return false; }
        let d = t.date_naive().num_days_from_ce() as i64;
        (d / 7) % 2 == 0
    }
    else if step_h == 720 { t.day() == 1 && t.hour() == 0 }
    else if step_h == 2160 { t.day() == 1 && t.hour() == 0 && (t.month() - 1) % 3 == 0 }
    else { false }
}
fn tick_level(t: DateTime<Local>, step_h: i64, major_h: i64) -> TickLevel {
    if is_aligned(t, major_h) { TickLevel::Major }
    else if is_aligned(t, step_h) {
        if step_h <= 12 && t.hour() == 0 { TickLevel::Mid } else { TickLevel::Minor }
    } else { TickLevel::None }
}
fn fr_weekday_short(w: Weekday) -> &'static str {
    match w {
        Weekday::Mon => "lun", Weekday::Tue => "mar", Weekday::Wed => "mer",
        Weekday::Thu => "jeu", Weekday::Fri => "ven", Weekday::Sat => "sam", Weekday::Sun => "dim",
    }
}
fn fr_month(m: u32) -> &'static str {
    match m {
        1 => "Jan", 2 => "Fév", 3 => "Mar", 4 => "Avr", 5 => "Mai", 6 => "Juin",
        7 => "Juil", 8 => "Aoû", 9 => "Sep", 10 => "Oct", 11 => "Nov", 12 => "Déc",
        _ => "?",
    }
}
fn format_tick_label(t: DateTime<Local>, step_h: i64, level: TickLevel) -> String {
    if level == TickLevel::None { return "".into(); }
    if step_h <= 12 {
        if t.hour() == 0 {
            format!("{} {:02}/{:02}", fr_weekday_short(t.weekday()), t.day(), t.month())
        } else { format!("{:02}h", t.hour()) }
    } else if step_h <= 72 {
        format!("{} {:02}/{:02}", fr_weekday_short(t.weekday()), t.day(), t.month())
    } else if step_h <= 336 {
        let week = t.iso_week().week();
        format!("S{} — {:02}/{:02}", week, t.day(), t.month())
    } else if step_h == 720 {
        format!("{} {}", fr_month(t.month()), t.year())
    } else {
        let q = (t.month() - 1) / 3 + 1;
        format!("T{} {}", q, t.year())
    }
}

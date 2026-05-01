use crate::csv_export;
use crate::desktop;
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
    daemon_logs: String,
    deps: tracker::Deps,

    action_pending: Option<ActionKind>,
    action_rx: Option<Receiver<ActionResult>>,

    is_fullscreen: bool,
    is_maximized: bool,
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
    fn label(&self) -> String {
        match self {
            ActionKind::DaemonStart => "Démarrage du daemon".into(),
            ActionKind::DaemonStop => "Arrêt du daemon".into(),
            ActionKind::DaemonRestart => "Redémarrage du daemon".into(),
            ActionKind::DaemonEnable => "Activation auto du daemon".into(),
            ActionKind::DaemonDisable => "Désactivation auto du daemon".into(),
            ActionKind::DaemonInstall => "Installation du daemon".into(),
            ActionKind::DaemonUninstall => "Désinstallation du daemon".into(),
            ActionKind::DesktopInstall => "Inscription au menu système".into(),
            ActionKind::DesktopUninstall => "Retrait du menu système".into(),
            ActionKind::InstallPkg(pkg) => format!("Installation du paquet {}", pkg),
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
        // Charge DejaVu Sans + DejaVu Sans Mono comme polices principales
        // (couvrent → · et tous les accents — la police par défaut d'egui en manque).
        let mut fonts = egui::FontDefinitions::default();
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

        let tracker_status = tracker::status();
        let mut app = Self {
            from_date: from, to_date: to,
            last_loaded_dates: None,
            events: Vec::new(), segments: Vec::new(), boots: Vec::new(),
            px_per_hour: 80.0, pan_offset: 0.0, fit_pending: true,
            status_msg: "Prêt — choisis une plage et clique « Charger » (ou Ctrl+R).".into(),
            loading: false, rx: None,
            tracker_enabled: tracker::is_enabled(),
            desktop_installed: desktop::is_installed(),
            show_install_dialog: matches!(tracker_status, TrackerStatus::NotInstalled),
            show_logs_window: false, daemon_logs: String::new(),
            deps: tracker::Deps::check(),
            tracker_status,
            action_pending: None, action_rx: None,
            is_fullscreen: false, is_maximized: false,
        };
        app.start_load();
        app
    }

    fn from_dt(&self) -> DateTime<Local> {
        Local.from_local_datetime(&self.from_date.and_hms_opt(0, 0, 0).unwrap())
            .single().unwrap_or_else(Local::now)
    }
    fn to_dt(&self) -> DateTime<Local> {
        Local.from_local_datetime(&self.to_date.and_hms_opt(23, 59, 59).unwrap())
            .single().unwrap_or_else(Local::now)
    }
    fn effective_to_dt(&self) -> DateTime<Local> { self.to_dt().min(Local::now()) }
    fn total_hours(&self) -> f32 {
        ((self.to_dt() - self.from_dt()).num_seconds() as f32 / 3600.0).max(0.001)
    }

    fn start_load(&mut self) {
        let from = self.from_dt();
        let to = self.effective_to_dt();
        if from >= to {
            self.status_msg = "Plage invalide ou entièrement dans le futur.".into();
            return;
        }
        self.loading = true;
        self.status_msg = "Chargement des événements…".into();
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
        Prefs { from_date: Some(self.from_date), to_date: Some(self.to_date) }.save();
    }

    fn spawn_action(&mut self, action: ActionKind) {
        self.action_pending = Some(action);
        self.status_msg = format!("{} en cours…", action.label());
        let (tx, rx) = mpsc::channel::<ActionResult>();
        self.action_rx = Some(rx);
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
            let msg = match res {
                Ok(()) => format!("✓ {}", action.label()),
                Err(e) => format!("✗ {} : {}", action.label(), e),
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
        if self.events.is_empty() {
            self.status_msg = "Aucun événement à exporter — charge d'abord (Ctrl+R).".into();
            return;
        }
        let file = format!("session-events-{}_au_{}.csv", self.from_date, self.to_date);
        if let Some(p) = rfd::FileDialog::new().set_file_name(&file).add_filter("CSV", &["csv"]).save_file() {
            match csv_export::export_events(&p, &self.events) {
                Ok(()) => self.status_msg = format!("CSV exporté : {}", p.display()),
                Err(e) => self.status_msg = format!("Erreur export : {e}"),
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
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            // Barre menus + indicateur daemon (en haut à droite avec point coloré)
            egui::menu::bar(ui, |ui| {
                ui.menu_button("Fichier", |ui| {
                    if ui.button("Charger maintenant (Ctrl+R)").clicked() { self.start_load(); ui.close_menu(); }
                    if ui.button("Exporter en CSV (Ctrl+E)").clicked() { self.do_export(); ui.close_menu(); }
                    ui.separator();
                    if ui.button("Quitter").clicked() { std::process::exit(0); }
                });
                ui.menu_button("Vue", |ui| {
                    if ui.button("Ajuster à la fenêtre (0)").clicked() {
                        self.fit_view(ctx.screen_rect().width());
                        ui.close_menu();
                    }
                    if ui.button("Aller à maintenant").clicked() {
                        self.scroll_to_now(ctx.screen_rect().width());
                        ui.close_menu();
                    }
                    let fs = if self.is_fullscreen { "Sortir du plein écran (F11)" } else { "Plein écran (F11)" };
                    if ui.button(fs).clicked() {
                        self.is_fullscreen = !self.is_fullscreen;
                        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.is_fullscreen));
                        ui.close_menu();
                    }
                    let mx = if self.is_maximized { "Restaurer la fenêtre (Ctrl+M)" } else { "Maximiser la fenêtre (Ctrl+M)" };
                    if ui.button(mx).clicked() {
                        self.is_maximized = !self.is_maximized;
                        ctx.send_viewport_cmd(ViewportCommand::Maximized(self.is_maximized));
                        ui.close_menu();
                    }
                });
                ui.menu_button("Outils", |ui| { self.draw_outils_menu(ui); });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (dot_color, txt) = match self.tracker_status {
                        TrackerStatus::InstalledRunning => {
                            let suffix = if self.tracker_enabled { "" } else { " (manuel)" };
                            (Color32::from_rgb(34,197,94), format!("daemon · ok{}", suffix))
                        }
                        TrackerStatus::InstalledStopped => (Color32::from_rgb(251,191,36), "daemon · arrêté".into()),
                        TrackerStatus::NotInstalled => (Color32::from_rgb(239,68,68), "daemon · absent".into()),
                    };
                    ui.label(RichText::new(txt).color(TEXT_DIM));
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), egui::Sense::hover());
                    ui.painter().circle_filled(rect.center(), 4.0, dot_color);
                    ui.add_space(8.0);
                    if let Some(action) = self.action_pending {
                        ui.separator();
                        ui.colored_label(ACCENT, format!("⏳ {}…", action.label()));
                    }
                });
            });

            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label("Du :");
                ui.add(egui_extras::DatePickerButton::new(&mut self.from_date).id_salt("from"));
                ui.label("au :");
                ui.add(egui_extras::DatePickerButton::new(&mut self.to_date).id_salt("to"));
                ui.separator();
                if ui.button("⏮ Hier").clicked() {
                    let t = Local::now().date_naive();
                    self.from_date = t - Duration::days(1);
                    self.to_date = t;
                }
                if ui.button("7 jours").clicked() {
                    let t = Local::now().date_naive();
                    self.from_date = t - Duration::days(7);
                    self.to_date = t;
                }
                if ui.button("30 jours").clicked() {
                    let t = Local::now().date_naive();
                    self.from_date = t - Duration::days(30);
                    self.to_date = t;
                }
                if ui.button("1 an").clicked() {
                    let t = Local::now().date_naive();
                    self.from_date = t - Duration::days(365);
                    self.to_date = t;
                }
                ui.separator();
                if ui.button("⤓ Ajuster").clicked() { self.fit_view(ctx.screen_rect().width()); }
                if ui.button("➜ Maintenant").clicked() { self.scroll_to_now(ctx.screen_rect().width()); }
            });
            ui.add_space(2.0);
            ui.label(RichText::new("Molette = zoom centré sur le pointeur · Clic-glisser = déplacer la timeline · F11 = plein écran")
                .small().color(TEXT_DIM));
            ui.add_space(2.0);
        });
    }

    fn draw_bottom_panel(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status_msg);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(format!("Zoom : {:.0} px/h", self.px_per_hour));
                });
            });
        });
    }

    fn draw_stats_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("stats").exact_width(STATS_W).resizable(false).show(ctx, |ui| {
            ui.heading("Statistiques");
            ui.separator();

            let from = self.from_dt();
            let to = self.to_dt();
            let eff = self.effective_to_dt();
            let total = (eff - from).max(Duration::zero());
            ui.label(RichText::new("Période").strong());
            ui.label(format!("Du {}", from.format("%Y-%m-%d %H:%M")));
            ui.label(format!("au {}", to.format("%Y-%m-%d %H:%M")));
            if eff < to {
                ui.label(RichText::new(format!("(arrêt à maintenant : {})", eff.format("%H:%M:%S")))
                    .small().color(TEXT_DIM));
            }
            ui.label(format!("Durée prise en compte : {}", fmt_duration(total)));
            ui.add_space(8.0);

            let buckets = self.compute_bucket_durations();
            let total_secs = total.num_seconds().max(1) as f64;

            ui.label(RichText::new("Durée par état").strong());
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
            ui.label(RichText::new("Compteurs").strong());
            ui.label(format!("• Démarrages : {}", n_boots));
            ui.label(format!("• Ouvertures de session : {}", n_logins));
            ui.label(format!("• Verrouillages : {}", n_locks));
            ui.label(format!("• Mises en veille écran : {}", n_sleeps));
        });
    }

    fn compute_bucket_durations(&self) -> Vec<(String, Duration, Color32)> {
        let mut map: HashMap<String, (Duration, Color32, u8)> = HashMap::new();
        let add = |label: String, dur: Duration, color: Color32, order: u8, map: &mut HashMap<String, (Duration, Color32, u8)>| {
            let entry = map.entry(label).or_insert((Duration::zero(), color, order));
            entry.0 = entry.0 + dur;
        };
        for s in &self.segments {
            let d = s.end - s.start;
            match &s.state {
                SegmentState::PowerOn         => add("Allumé".into(), d, s.state.color(), 0, &mut map),
                SegmentState::PowerOff        => add("Éteint / reboot".into(), d, s.state.color(), 1, &mut map),
                SegmentState::SessionOpen(u)  => add(format!("Session {}", u), d, s.state.color(), 2, &mut map),
                SegmentState::SessionLocked(u)=> add(format!("Session {} (verrouillée)", u), d, s.state.color(), 3, &mut map),
                SegmentState::SessionClosed   => add("Aucune session".into(), d, s.state.color(), 4, &mut map),
                SegmentState::ScreenOn        => add("Écran actif".into(), d, s.state.color(), 5, &mut map),
                SegmentState::ScreenOff       => add("Écran en veille".into(), d, s.state.color(), 6, &mut map),
                SegmentState::Unknown         => add("Inconnu".into(), d, s.state.color(), 7, &mut map),
            }
        }
        let mut v: Vec<(String, Duration, Color32, u8)> =
            map.into_iter().map(|(k, (d, c, o))| (k, d, c, o)).collect();
        v.sort_by(|a, b| a.3.cmp(&b.3).then_with(|| a.0.cmp(&b.0)));
        v.into_iter().map(|(k, d, c, _)| (k, d, c)).collect()
    }

    // ===== Outils menu =====
    fn draw_outils_menu(&mut self, ui: &mut egui::Ui) {
        let busy = self.action_pending.is_some();
        let installed = !matches!(self.tracker_status, TrackerStatus::NotInstalled);
        let running = matches!(self.tracker_status, TrackerStatus::InstalledRunning);

        ui.label(RichText::new("Daemon de suivi").strong().color(Color32::from_rgb(106,160,255)));
        ui.separator();
        ui.indent("daemon-actions", |ui| {
            ui.add_enabled_ui(!busy, |ui| {
                if !installed {
                    if ui.button("Installer le daemon").clicked() {
                        self.spawn_action(ActionKind::DaemonInstall); ui.close_menu();
                    }
                } else {
                    ui.add_enabled_ui(!running, |ui| {
                        if ui.button("▶ Démarrer le daemon").clicked() { self.spawn_action(ActionKind::DaemonStart); ui.close_menu(); }
                    });
                    ui.add_enabled_ui(running, |ui| {
                        if ui.button("⏹ Arrêter le daemon").clicked() { self.spawn_action(ActionKind::DaemonStop); ui.close_menu(); }
                    });
                    if ui.button("↻ Redémarrer le daemon").clicked() { self.spawn_action(ActionKind::DaemonRestart); ui.close_menu(); }
                    ui.add_space(4.0);
                    let mut auto = self.tracker_enabled;
                    if ui.checkbox(&mut auto, "Démarrer le daemon automatiquement").clicked() {
                        self.spawn_action(if auto { ActionKind::DaemonEnable } else { ActionKind::DaemonDisable });
                        ui.close_menu();
                    }
                    ui.add_space(4.0);
                    if ui.button("📜 Voir les logs du daemon").clicked() {
                        self.daemon_logs = tracker::last_logs(100).unwrap_or_else(|e| format!("Erreur : {e}"));
                        self.show_logs_window = true;
                        ui.close_menu();
                    }
                    if ui.button("🗑 Désinstaller le daemon").clicked() { self.spawn_action(ActionKind::DaemonUninstall); ui.close_menu(); }
                }
            });
        });

        ui.add_space(8.0);
        ui.label(RichText::new("Intégration au menu système").strong().color(Color32::from_rgb(106,160,255)));
        ui.separator();
        ui.indent("desktop-actions", |ui| {
            let status = if self.desktop_installed { "✓ inscrit dans Activités" } else { "✗ non inscrit" };
            let status_color = if self.desktop_installed { Color32::from_rgb(34,197,94) } else { Color32::from_rgb(251,191,36) };
            ui.colored_label(status_color, status);
            ui.add_enabled_ui(!busy, |ui| {
                if !self.desktop_installed {
                    if ui.button("Inscrire dans le menu système").clicked() { self.spawn_action(ActionKind::DesktopInstall); ui.close_menu(); }
                } else {
                    if ui.button("Retirer du menu système").clicked() { self.spawn_action(ActionKind::DesktopUninstall); ui.close_menu(); }
                }
            });
        });

        ui.add_space(8.0);
        ui.label(RichText::new("Dépendances système").strong().color(Color32::from_rgb(106,160,255)));
        ui.separator();
        ui.indent("deps", |ui| {
            // (nom, présent, optionnel, paquet apt si manquant)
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
                    let suffix = if optional { " (optionnel)" } else { "" };
                    ui.colored_label(color, format!("{} {}{}", mark, name, suffix));
                    if !ok && !optional {
                        if let Some(pkg) = pkg {
                            ui.add_enabled_ui(!busy, |ui| {
                                if ui.button("📦 Installer").clicked() {
                                    self.spawn_action(ActionKind::InstallPkg(pkg));
                                    ui.close_menu();
                                }
                            });
                        }
                    }
                });
            }
            ui.add_space(4.0);
            if ui.button("↻ Re-vérifier").clicked() { self.deps = tracker::Deps::check(); }
        });
    }

    fn draw_install_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_install_dialog { return; }
        let busy = self.action_pending.is_some();
        egui::Window::new("Installer le daemon")
            .collapsible(false).resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label("Le daemon screen-state-tracker n'est pas installé.");
                ui.label("Il enregistre les événements écran, verrouillage et mise en veille");
                ui.label("dans le journal système — la timeline sera plus précise pour le futur.");
                ui.add_space(6.0);
                if !self.deps.all_ok() {
                    ui.colored_label(Color32::from_rgb(251,191,36),
                        "⚠ Une dépendance manque. Voir le menu Outils.");
                    ui.add_space(4.0);
                }
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(!busy, |ui| {
                        if ui.button("Installer maintenant").clicked() {
                            self.spawn_action(ActionKind::DaemonInstall);
                            self.show_install_dialog = false;
                        }
                    });
                    if ui.button("Plus tard").clicked() { self.show_install_dialog = false; }
                });
            });
    }

    fn draw_logs_window(&mut self, ctx: &egui::Context) {
        if !self.show_logs_window { return; }
        let mut open = true;
        egui::Window::new("Logs du daemon")
            .open(&mut open).default_size(Vec2::new(700.0, 400.0)).resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("↻ Rafraîchir").clicked() {
                        self.daemon_logs = tracker::last_logs(200).unwrap_or_else(|e| format!("Erreur : {e}"));
                    }
                    ui.label("(100–200 dernières lignes)");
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
        let tracks = [
            (Track::Power, "Alimentation", "PC on / off"),
            (Track::Session, "Session", "user / verrouillée"),
            (Track::Screen, "Écran", "actif / veille"),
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
                        seg.state.label(), FontId::proportional(11.0), txt_color);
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
                let label = format!("{} · {}", ev.timestamp.format("%H:%M:%S"), ev.kind.label());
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
                        painter.text(veil.center(), Align2::CENTER_CENTER, "futur — pas encore arrivé",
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
                    "maintenant", FontId::proportional(10.0), ACCENT);
            }
        }

        if let Some((state, s, e)) = tooltip {
            let dur = e - s;
            egui::show_tooltip_at_pointer(ui.ctx(),
                egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("seg-tip-layer")),
                egui::Id::new("seg-tip"), |ui| {
                    ui.label(RichText::new(state.label()).strong());
                    ui.label(format!("{} → {}", s.format("%d/%m %H:%M:%S"), e.format("%d/%m %H:%M:%S")));
                    ui.label(format!("Durée : {}", fmt_duration(dur)));
                });
        }
    }
}

// ===== Helpers ticks =====

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TickLevel { None, Minor, Mid, Major }

fn pick_nice_step(h: f32) -> i64 {
    for &n in NICE_STEPS_H { if (n as f32) >= h { return n; } }
    *NICE_STEPS_H.last().unwrap()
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

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum EventKind {
    Boot,
    Reboot,
    Shutdown,
    SessionOpen,
    SessionClose,
    ScreenSleep,
    ScreenWake,
    SessionLock,
    SessionUnlock,
    SystemSuspend,
    SystemResume,
}

impl EventKind {
    pub fn label(&self) -> &'static str {
        match self {
            EventKind::Boot => "Démarrage",
            EventKind::Reboot => "Redémarrage",
            EventKind::Shutdown => "Arrêt",
            EventKind::SessionOpen => "Ouverture session",
            EventKind::SessionClose => "Fermeture session",
            EventKind::ScreenSleep => "Mise en veille écran",
            EventKind::ScreenWake => "Sortie de veille écran",
            EventKind::SessionLock => "Verrouillage",
            EventKind::SessionUnlock => "Déverrouillage",
            EventKind::SystemSuspend => "Suspend système",
            EventKind::SystemResume => "Reprise système",
        }
    }

    pub fn track(&self) -> Track {
        match self {
            EventKind::Boot | EventKind::Reboot | EventKind::Shutdown | EventKind::SystemSuspend | EventKind::SystemResume => Track::Power,
            EventKind::SessionOpen | EventKind::SessionClose | EventKind::SessionLock | EventKind::SessionUnlock => Track::Session,
            EventKind::ScreenSleep | EventKind::ScreenWake => Track::Screen,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Track {
    Power,
    Session,
    Screen,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Source {
    Journalctl,
    OpenRazer,
    ScreenTracker,
}

impl Source {
    pub fn label(&self) -> &'static str {
        match self {
            Source::Journalctl => "journalctl",
            Source::OpenRazer => "openrazer",
            Source::ScreenTracker => "screen-tracker",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Event {
    pub timestamp: DateTime<Local>,
    pub kind: EventKind,
    pub source: Source,
    pub user: Option<String>,
    pub session_id: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SegmentState {
    PowerOn,
    PowerOff,
    SessionOpen(String),     // user
    SessionLocked(String),   // user, session verrouillée
    SessionClosed,
    ScreenOn,
    ScreenOff,
    Unknown,
}

impl SegmentState {
    pub fn label(&self) -> String {
        match self {
            SegmentState::PowerOn => "Allumé".into(),
            SegmentState::PowerOff => "Éteint / reboot".into(),
            SegmentState::SessionOpen(u) => u.clone(),
            SegmentState::SessionLocked(u) => format!("{} (verrouillée)", u),
            SegmentState::SessionClosed => "Aucune session".into(),
            SegmentState::ScreenOn => "Écran actif".into(),
            SegmentState::ScreenOff => "En veille".into(),
            SegmentState::Unknown => "Inconnu".into(),
        }
    }

    pub fn color(&self) -> egui::Color32 {
        use egui::Color32 as C;
        match self {
            SegmentState::PowerOn => C::from_rgb(34, 197, 94),
            SegmentState::PowerOff => C::from_rgb(239, 68, 68),
            SegmentState::SessionOpen(_) => C::from_rgb(34, 197, 94),
            SegmentState::SessionLocked(_) => C::from_rgb(251, 191, 36),
            SegmentState::SessionClosed => C::from_rgb(239, 68, 68),
            SegmentState::ScreenOn => C::from_rgb(56, 189, 248),
            SegmentState::ScreenOff => C::from_rgb(167, 139, 250),
            SegmentState::Unknown => C::from_rgb(75, 85, 99),
        }
    }
}

/// Format une durée en j/h/m/s, en s'adaptant à l'ordre de grandeur.
pub fn fmt_duration(d: chrono::Duration) -> String {
    let total = d.num_seconds().max(0);
    let days = total / 86_400;
    let hours = (total % 86_400) / 3_600;
    let mins = (total % 3_600) / 60;
    let secs = total % 60;
    if days > 0 {
        format!("{} j {:02} h {:02} min {:02} s", days, hours, mins, secs)
    } else if hours > 0 {
        format!("{} h {:02} min {:02} s", hours, mins, secs)
    } else if mins > 0 {
        format!("{} min {:02} s", mins, secs)
    } else {
        format!("{} s", secs)
    }
}

#[derive(Debug, Clone)]
pub struct Segment {
    pub track: Track,
    pub start: DateTime<Local>,
    pub end: DateTime<Local>,
    pub state: SegmentState,
}

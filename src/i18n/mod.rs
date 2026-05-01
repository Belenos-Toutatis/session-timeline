//! i18n : 30 langues, dispatch par enum.

use serde::{Deserialize, Serialize};

mod en; mod fr; mod qc; mod es; mod pt; mod de; mod nl; mod it; mod ro;
mod da; mod sv; mod no; mod fi;
mod pl; mod cs; mod sk; mod hu; mod el; mod tr; mod eu;
mod ar; mod he;
mod zh; mod ja; mod ko;
mod hi; mod th; mod vi; mod id; mod si;
mod br; mod al;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Lang {
    En, Fr, Qc, Es, Pt, De, Nl, It, Ro,
    Da, Sv, No, Fi,
    Pl, Cs, Sk, Hu, El, Tr, Eu,
    Ar, He,
    Zh, Ja, Ko,
    Hi, Th, Vi, Id, Si,
    Br, Al,
}

impl Default for Lang {
    fn default() -> Self { Lang::from_system() }
}

impl Lang {
    /// Toutes les langues, dans l'ordre d'affichage du menu (regroupées par famille/région).
    pub fn all_grouped() -> &'static [LangGroup] {
        &GROUPS
    }

    /// Détecte la langue depuis $LANG / $LC_ALL. Fallback : English.
    pub fn from_system() -> Self {
        let raw = std::env::var("LANG")
            .or_else(|_| std::env::var("LC_ALL"))
            .unwrap_or_default()
            .to_ascii_lowercase();
        let lang_part = raw.split(|c: char| c == '_' || c == '.' || c == '@').next().unwrap_or("");
        let country_part = raw.split('_').nth(1)
            .map(|s| s.split(|c: char| c == '.' || c == '@').next().unwrap_or(""))
            .unwrap_or("");
        match (lang_part, country_part) {
            ("fr", "ca") => Lang::Qc,
            ("fr", _)    => Lang::Fr,
            ("es", _) => Lang::Es, ("pt", _) => Lang::Pt, ("de", _) => Lang::De,
            ("nl", _) => Lang::Nl, ("it", _) => Lang::It, ("ro", _) => Lang::Ro,
            ("da", _) => Lang::Da, ("sv", _) => Lang::Sv,
            ("nb", _) | ("nn", _) | ("no", _) => Lang::No,
            ("fi", _) => Lang::Fi,
            ("pl", _) => Lang::Pl, ("cs", _) => Lang::Cs, ("sk", _) => Lang::Sk,
            ("hu", _) => Lang::Hu, ("el", _) => Lang::El, ("tr", _) => Lang::Tr,
            ("eu", _) => Lang::Eu,
            ("ar", _) => Lang::Ar, ("he", _) | ("iw", _) => Lang::He,
            ("zh", _) => Lang::Zh, ("ja", _) => Lang::Ja, ("ko", _) => Lang::Ko,
            ("hi", _) => Lang::Hi, ("th", _) => Lang::Th, ("vi", _) => Lang::Vi,
            ("id", _) => Lang::Id, ("si", _) => Lang::Si,
            ("br", _) => Lang::Br,
            _ => Lang::En,
        }
    }

    /// Nom natif de la langue (« Français », « Deutsch », « 日本語 »...).
    pub fn native_name(&self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Fr => "Français",
            Lang::Qc => "Français québécois",
            Lang::Eu => "Euskara",
            Lang::Es => "Español",
            Lang::Pt => "Português",
            Lang::De => "Deutsch",
            Lang::Nl => "Vlaams",
            Lang::It => "Italiano",
            Lang::Ro => "Română",
            Lang::Da => "Dansk",
            Lang::Sv => "Svenska",
            Lang::No => "Norsk",
            Lang::Fi => "Suomi",
            Lang::Pl => "Polski",
            Lang::Cs => "Čeština",
            Lang::Sk => "Slovenčina",
            Lang::Hu => "Magyar",
            Lang::El => "Ελληνικά",
            Lang::Tr => "Türkçe",
            Lang::Ar => "العربية",
            Lang::He => "עברית",
            Lang::Zh => "中文",
            Lang::Ja => "日本語",
            Lang::Ko => "한국어",
            Lang::Hi => "हिन्दी",
            Lang::Th => "ไทย",
            Lang::Vi => "Tiếng Việt",
            Lang::Id => "Bahasa Indonesia",
            Lang::Si => "සිංහල",
            Lang::Br => "Brezhoneg",
            Lang::Al => "Elsässisch",
        }
    }

    /// Drapeau emoji (regional indicator letters).
    pub fn flag(&self) -> &'static str {
        match self {
            Lang::En => "🇬🇧",
            Lang::Fr => "🇫🇷",
            Lang::Qc => "🇨🇦",
            Lang::Eu => "🇪🇸",
            Lang::Es => "🇪🇸",
            Lang::Pt => "🇵🇹",
            Lang::De => "🇩🇪",
            Lang::Nl => "🇧🇪",   // Flamand = Belgique
            Lang::It => "🇮🇹",
            Lang::Ro => "🇷🇴",
            Lang::Da => "🇩🇰",
            Lang::Sv => "🇸🇪",
            Lang::No => "🇳🇴",
            Lang::Fi => "🇫🇮",
            Lang::Pl => "🇵🇱",
            Lang::Cs => "🇨🇿",
            Lang::Sk => "🇸🇰",
            Lang::Hu => "🇭🇺",
            Lang::El => "🇬🇷",
            Lang::Tr => "🇹🇷",
            Lang::Ar => "🇸🇦",
            Lang::He => "🇮🇱",
            Lang::Zh => "🇨🇳",
            Lang::Ja => "🇯🇵",
            Lang::Ko => "🇰🇷",
            Lang::Hi => "🇮🇳",
            Lang::Th => "🇹🇭",
            Lang::Vi => "🇻🇳",
            Lang::Id => "🇮🇩",
            Lang::Si => "🇱🇰",
            Lang::Br => "⚐",      // pas d'emoji standard, drapeau générique
            Lang::Al => "⚐",
        }
    }

    /// Marque les langues régionales avec une qualité de traduction limitée.
    pub fn is_regional_approximation(&self) -> bool {
        matches!(self, Lang::Br | Lang::Al)
    }

    /// Renvoie le bundle de chaînes traduites.
    pub fn t(&self) -> &'static Strings {
        match self {
            Lang::En => &en::STRINGS,  Lang::Fr => &fr::STRINGS,
            Lang::Qc => &qc::STRINGS,
            Lang::Es => &es::STRINGS,  Lang::Pt => &pt::STRINGS,
            Lang::De => &de::STRINGS,  Lang::Nl => &nl::STRINGS,
            Lang::It => &it::STRINGS,  Lang::Ro => &ro::STRINGS,
            Lang::Da => &da::STRINGS,  Lang::Sv => &sv::STRINGS,
            Lang::No => &no::STRINGS,  Lang::Fi => &fi::STRINGS,
            Lang::Pl => &pl::STRINGS,  Lang::Cs => &cs::STRINGS,
            Lang::Sk => &sk::STRINGS,  Lang::Hu => &hu::STRINGS,
            Lang::El => &el::STRINGS,  Lang::Tr => &tr::STRINGS,
            Lang::Eu => &eu::STRINGS,
            Lang::Ar => &ar::STRINGS,  Lang::He => &he::STRINGS,
            Lang::Zh => &zh::STRINGS,  Lang::Ja => &ja::STRINGS,
            Lang::Ko => &ko::STRINGS,
            Lang::Hi => &hi::STRINGS,  Lang::Th => &th::STRINGS,
            Lang::Vi => &vi::STRINGS,  Lang::Id => &id::STRINGS,
            Lang::Si => &si::STRINGS,
            Lang::Br => &br::STRINGS,  Lang::Al => &al::STRINGS,
        }
    }
}

pub struct LangGroup {
    pub label: &'static str,
    pub langs: &'static [Lang],
}

const GROUPS: &[LangGroup] = &[
    LangGroup { label: "Romance",       langs: &[Lang::Fr, Lang::Qc, Lang::Es, Lang::Pt, Lang::It, Lang::Ro] },
    LangGroup { label: "Germanic",      langs: &[Lang::En, Lang::De, Lang::Nl, Lang::Da, Lang::Sv, Lang::No] },
    LangGroup { label: "Slavic",        langs: &[Lang::Pl, Lang::Cs, Lang::Sk] },
    LangGroup { label: "Other European",langs: &[Lang::El, Lang::Hu, Lang::Fi, Lang::Tr, Lang::Eu] },
    LangGroup { label: "Middle East",   langs: &[Lang::Ar, Lang::He] },
    LangGroup { label: "East Asian",    langs: &[Lang::Zh, Lang::Ja, Lang::Ko] },
    LangGroup { label: "South / SE Asian", langs: &[Lang::Hi, Lang::Th, Lang::Vi, Lang::Id, Lang::Si] },
    LangGroup { label: "Regional",      langs: &[Lang::Br, Lang::Al] },
];

/// Toutes les chaînes UI traduisibles. ~80 chaînes. À garder synchronisé entre toutes les langues.
pub struct Strings {
    // ----- Menus
    pub menu_file:        &'static str,
    pub menu_view:        &'static str,
    pub menu_tools:       &'static str,
    pub menu_load_now:    &'static str,
    pub menu_export_csv:  &'static str,
    pub menu_quit:        &'static str,
    pub menu_fit:         &'static str,
    pub menu_go_now:      &'static str,
    pub menu_fullscreen:  &'static str,
    pub menu_exit_fs:     &'static str,
    pub menu_maximize:    &'static str,
    pub menu_restore:     &'static str,

    // ----- Outils : daemon
    pub tools_daemon:        &'static str,
    pub tools_install_d:     &'static str,
    pub tools_start_d:       &'static str,
    pub tools_stop_d:        &'static str,
    pub tools_restart_d:     &'static str,
    pub tools_autostart:     &'static str,
    pub tools_view_logs:     &'static str,
    pub tools_uninstall_d:   &'static str,
    // ----- Outils : intégration menu
    pub tools_desktop:       &'static str,
    pub tools_registered:    &'static str,
    pub tools_not_registered:&'static str,
    pub tools_register:      &'static str,
    pub tools_unregister:    &'static str,
    // ----- Outils : deps
    pub tools_deps:          &'static str,
    pub tools_install_pkg:   &'static str,
    pub tools_recheck:       &'static str,
    pub tools_optional:      &'static str,
    // ----- Outils : langue
    pub tools_lang:          &'static str,
    pub regional_warn:       &'static str,

    // ----- Range bar
    pub btn_yesterday:       &'static str,
    pub btn_7days:           &'static str,
    pub btn_30days:          &'static str,
    pub btn_1year:           &'static str,
    pub btn_fit:             &'static str,
    pub btn_now:             &'static str,
    pub label_from:          &'static str,
    pub label_to:            &'static str,
    pub hint_zoom_pan:       &'static str,

    // ----- Daemon status (top right)
    pub daemon_active:       &'static str,
    pub daemon_stopped:      &'static str,
    pub daemon_absent:       &'static str,
    pub daemon_manual:       &'static str,

    // ----- Stats
    pub stats_title:         &'static str,
    pub stats_period:        &'static str,
    pub stats_period_from:   &'static str,
    pub stats_period_to:     &'static str,
    pub stats_until_now:     &'static str,
    pub stats_total_dur:     &'static str,
    pub stats_dur_per_state: &'static str,
    pub stats_counters:      &'static str,
    pub stats_boots:         &'static str,
    pub stats_logins:        &'static str,
    pub stats_locks:         &'static str,
    pub stats_screen_sleeps: &'static str,
    pub track_power_label:   &'static str,
    pub track_power_sub:     &'static str,
    pub track_session_label: &'static str,
    pub track_session_sub:   &'static str,
    pub track_screen_label:  &'static str,
    pub track_screen_sub:    &'static str,

    // ----- États segments
    pub state_on:            &'static str,
    pub state_off_reboot:    &'static str,
    pub state_session_word:  &'static str,   // « Session » (préfixe)
    pub state_locked_suf:    &'static str,   // « (verrouillée) » (suffixe)
    pub state_no_session:    &'static str,
    pub state_screen_active: &'static str,
    pub state_screen_sleep:  &'static str,
    pub state_unknown:       &'static str,

    // ----- Événements
    pub ev_boot:             &'static str,
    pub ev_reboot:           &'static str,
    pub ev_shutdown:         &'static str,
    pub ev_session_open:     &'static str,
    pub ev_session_close:    &'static str,
    pub ev_screen_sleep:     &'static str,
    pub ev_screen_wake:      &'static str,
    pub ev_lock:             &'static str,
    pub ev_unlock:           &'static str,
    pub ev_suspend:          &'static str,
    pub ev_resume:           &'static str,

    // ----- Status messages / dialogs
    pub msg_ready:           &'static str,
    pub msg_loading:         &'static str,
    pub msg_invalid_range:   &'static str,
    pub msg_export_empty:    &'static str,
    pub msg_export_ok:       &'static str,
    pub msg_export_err:      &'static str,
    pub action_in_progress:  &'static str,

    // ----- Tooltip / overlays
    pub tooltip_duration:    &'static str,
    pub veil_future:         &'static str,
    pub now_label:           &'static str,

    // ----- Logs window
    pub logs_title:          &'static str,
    pub logs_refresh:        &'static str,

    // ----- Install dialog
    pub dlg_title:           &'static str,
    pub dlg_l1:              &'static str,
    pub dlg_l2:              &'static str,
    pub dlg_install_now:     &'static str,
    pub dlg_later:           &'static str,
    pub dlg_dep_warn:        &'static str,

    // ----- Action labels (longs, utilisés dans status)
    pub act_d_start:         &'static str,
    pub act_d_stop:          &'static str,
    pub act_d_restart:       &'static str,
    pub act_d_enable:        &'static str,
    pub act_d_disable:       &'static str,
    pub act_d_install:       &'static str,
    pub act_d_uninstall:     &'static str,
    pub act_desk_install:    &'static str,
    pub act_desk_uninstall:  &'static str,
    pub act_pkg_install:     &'static str,   // « Installation du paquet {} »
}

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::paths::{home, safe_write, validated_home};

const SCRIPT_NAME: &str = "screen-state-tracker";
pub const SERVICE_NAME: &str = "screen-state-tracker.service";

fn script_path() -> PathBuf { home().join(".local/bin").join(SCRIPT_NAME) }
fn service_path() -> PathBuf { home().join(".config/systemd/user").join(SERVICE_NAME) }

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackerStatus {
    NotInstalled,
    InstalledStopped,
    InstalledRunning,
}

pub fn status() -> TrackerStatus {
    if !script_path().exists() || !service_path().exists() {
        return TrackerStatus::NotInstalled;
    }
    let out = Command::new("systemctl")
        .args(["--user", "is-active", SERVICE_NAME])
        .output();
    match out {
        Ok(o) => {
            let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if s == "active" { TrackerStatus::InstalledRunning } else { TrackerStatus::InstalledStopped }
        }
        Err(_) => TrackerStatus::InstalledStopped,
    }
}

/// Vrai si le service est `enabled` (démarrage automatique à l'ouverture de session).
pub fn is_enabled() -> bool {
    let out = Command::new("systemctl")
        .args(["--user", "is-enabled", SERVICE_NAME])
        .output();
    match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout).trim() == "enabled",
        Err(_) => false,
    }
}

/// Vérifie la disponibilité des binaires nécessaires au daemon.
pub struct Deps {
    pub dbus_monitor: bool,
    pub systemd_cat: bool,
    pub journalctl: bool,
    /// Optionnel : openrazer-daemon, source supplémentaire d'événements écran
    /// (utile uniquement si l'utilisateur a un périphérique Razer).
    pub openrazer: bool,
}

impl Deps {
    pub fn check() -> Self {
        Self {
            dbus_monitor: which("dbus-monitor"),
            systemd_cat: which("systemd-cat"),
            journalctl: which("journalctl"),
            openrazer: which("openrazer-daemon"),
        }
    }
    pub fn all_ok(&self) -> bool { self.dbus_monitor && self.systemd_cat && self.journalctl }
}

// Recherche manuelle dans $PATH : évite de dépendre du binaire `which`
// (non POSIX) et ferme la fenêtre où un faux `which` placé en tête de PATH
// par un attaquant fausserait la détection des dépendances.
// On teste aussi le bit exécutable (équivalent `access(X_OK)`) pour ne pas
// faux-positiver sur un fichier régulier non exécutable laissé par une
// désinstallation partielle.
fn which(bin: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    if bin.is_empty() || bin.contains('/') {
        return false;
    }
    let Ok(path) = std::env::var("PATH") else { return false; };
    path.split(':')
        .filter(|d| !d.is_empty())
        .map(|d| Path::new(d).join(bin))
        .any(|p| {
            std::fs::metadata(&p)
                .map(|m| m.is_file() && (m.permissions().mode() & 0o111) != 0)
                .unwrap_or(false)
        })
}

const SCRIPT_CONTENT: &str = r#"#!/usr/bin/env bash
# screen-state-tracker — logue les événements écran/session dans le journal.
# Service utilisateur. Consulter : journalctl --user -t screen-tracker
set -u
log() { echo "$1" | systemd-cat -t screen-tracker -p info; }
log "demarrage du tracker (PID $$)"
trap 'log "arret du tracker"; kill 0 2>/dev/null' EXIT INT TERM

{
  dbus-monitor --session "type='signal',interface='org.gnome.ScreenSaver',member='ActiveChanged'" 2>/dev/null \
  | while read -r line; do
      if [[ "$line" =~ boolean[[:space:]]+true ]]; then log "ECRAN_VEILLE"
      elif [[ "$line" =~ boolean[[:space:]]+false ]]; then log "ECRAN_REVEIL"; fi
    done
} &
{
  dbus-monitor --system \
    "type='signal',interface='org.freedesktop.login1.Session',member='Lock'" \
    "type='signal',interface='org.freedesktop.login1.Session',member='Unlock'" 2>/dev/null \
  | while read -r line; do
      case "$line" in
        *member=Lock*)   log "SESSION_LOCK" ;;
        *member=Unlock*) log "SESSION_UNLOCK" ;;
      esac
    done
} &
{
  dbus-monitor --system "type='signal',interface='org.freedesktop.login1.Manager',member='PrepareForSleep'" 2>/dev/null \
  | while read -r line; do
      if [[ "$line" =~ boolean[[:space:]]+true ]]; then log "SYSTEM_SUSPEND"
      elif [[ "$line" =~ boolean[[:space:]]+false ]]; then log "SYSTEM_RESUME"; fi
    done
} &
wait
"#;

const SERVICE_CONTENT: &str = "[Unit]
Description=Tracker des événements écran et session (DBus -> journal)
After=graphical-session.target
PartOf=graphical-session.target

[Service]
Type=simple
ExecStart=%h/.local/bin/screen-state-tracker
Restart=on-failure
RestartSec=5

# Durcissement (defense-in-depth — le script ne fait que lire DBus et écrire
# dans le journal user, donc rien de tout ceci n'a d'impact fonctionnel).
NoNewPrivileges=yes
PrivateTmp=yes
ProtectSystem=strict
ProtectKernelTunables=yes
ProtectKernelModules=yes
ProtectControlGroups=yes
LockPersonality=yes
RestrictRealtime=yes
RestrictSUIDSGID=yes
RestrictNamespaces=yes
SystemCallArchitectures=native

[Install]
WantedBy=default.target
";

pub fn install() -> Result<()> {
    validated_home()?;

    let sp = script_path();
    let svc = service_path();
    let sp_parent = sp.parent().context("script_path() sans parent")?;
    let svc_parent = svc.parent().context("service_path() sans parent")?;
    std::fs::create_dir_all(sp_parent).context("création ~/.local/bin")?;
    std::fs::create_dir_all(svc_parent).context("création ~/.config/systemd/user")?;
    safe_write(&sp, SCRIPT_CONTENT.as_bytes(), 0o755).context("écriture du script")?;
    safe_write(&svc, SERVICE_CONTENT.as_bytes(), 0o644).context("écriture du service")?;

    sysctl(&["daemon-reload"])?;
    sysctl(&["enable", "--now", SERVICE_NAME])?;
    Ok(())
}

pub fn uninstall() -> Result<()> {
    // Ignorer les erreurs (le service peut déjà être stoppé/désactivé).
    let _ = sysctl(&["disable", "--now", SERVICE_NAME]);
    let _ = std::fs::remove_file(service_path());
    let _ = std::fs::remove_file(script_path());
    let _ = sysctl(&["daemon-reload"]);
    Ok(())
}

pub fn start_daemon() -> Result<()>  { sysctl(&["start", SERVICE_NAME]) }
pub fn stop_daemon() -> Result<()>   { sysctl(&["stop", SERVICE_NAME]) }
pub fn enable_daemon() -> Result<()> { sysctl(&["enable", SERVICE_NAME]) }
pub fn disable_daemon() -> Result<()>{ sysctl(&["disable", SERVICE_NAME]) }
pub fn restart_daemon() -> Result<()>{ sysctl(&["restart", SERVICE_NAME]) }

fn sysctl(args: &[&str]) -> Result<()> {
    let out = Command::new("systemctl")
        .arg("--user")
        .args(args)
        .output()
        .with_context(|| format!("systemctl --user {:?}", args))?;
    if !out.status.success() {
        anyhow::bail!("systemctl {:?} : {}", args, String::from_utf8_lossy(&out.stderr));
    }
    Ok(())
}

/// Installe un paquet apt via pkexec (dialogue PolicyKit GNOME pour le mot de passe).
pub fn install_apt_package(pkg: &str) -> Result<()> {
    // Whitelist conforme à la spec apt (Debian Policy §5.6.7) : empêche
    // qu'une éventuelle source dynamique future puisse glisser une option
    // (`--`) ou un métacaractère interprété par env/pkexec.
    let valid = !pkg.is_empty()
        && pkg.len() <= 64
        && pkg.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '+' | '-'))
        && !pkg.starts_with('-');
    if !valid {
        anyhow::bail!("nom de paquet apt invalide : {pkg:?}");
    }

    // `env -i` neutralise l'environnement hérité (défense en profondeur
    // au-dessus de la sanitization déjà faite par pkexec) ; `--` empêche
    // apt-get de traiter `pkg` comme une option.
    let out = Command::new("pkexec")
        .args([
            "env",
            "-i",
            "PATH=/usr/sbin:/usr/bin:/sbin:/bin",
            "DEBIAN_FRONTEND=noninteractive",
            "LC_ALL=C",
            "apt-get",
            "install",
            "-y",
            "--",
            pkg,
        ])
        .output()
        .with_context(|| format!("pkexec apt-get install {}", pkg))?;
    if !out.status.success() {
        anyhow::bail!("apt-get install {} : {}", pkg, String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(())
}

/// Récupère les n dernières lignes des logs du daemon.
pub fn last_logs(n: usize) -> Result<String> {
    let out = Command::new("journalctl")
        .args([
            "--user", "-u", SERVICE_NAME,
            "-n", &n.to_string(),
            "--no-pager", "-o", "short-iso",
        ])
        .output()
        .context("journalctl --user -u screen-state-tracker.service")?;
    if !out.status.success() {
        anyhow::bail!("journalctl a échoué : {}", String::from_utf8_lossy(&out.stderr));
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

//! Intégration au menu d'applications GNOME : pose .desktop, icône, et un wrapper
//! de désinstallation graphique (zenity) accessible depuis Activités sans terminal.

use anyhow::{Context, Result};
use std::path::PathBuf;
use std::process::Command;

const APP_NAME: &str = "Session Timeline";
const APP_ID: &str = "session-timeline";
const UNINST_ID: &str = "session-timeline-uninstall";

fn home() -> PathBuf {
    std::env::var("HOME").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("/root"))
}
fn bin_dir() -> PathBuf { home().join(".local/bin") }
fn apps_dir() -> PathBuf { home().join(".local/share/applications") }
fn icons_dir() -> PathBuf { home().join(".local/share/icons/hicolor/scalable/apps") }

fn binary_symlink() -> PathBuf { bin_dir().join(APP_ID) }
fn uninstall_script() -> PathBuf { bin_dir().join(UNINST_ID) }
fn uninstall_gui() -> PathBuf { bin_dir().join(format!("{}-gui", UNINST_ID)) }
fn desktop_file() -> PathBuf { apps_dir().join(format!("{}.desktop", APP_ID)) }
fn uninstall_desktop() -> PathBuf { apps_dir().join(format!("{}.desktop", UNINST_ID)) }
fn icon_file() -> PathBuf { icons_dir().join(format!("{}.svg", APP_ID)) }

pub fn is_installed() -> bool {
    desktop_file().exists() && binary_symlink().exists()
}

pub const ICON_SVG: &str = include_str!("../assets/session-timeline.svg");

fn make_executable(p: &PathBuf) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut perm = std::fs::metadata(p)?.permissions();
    perm.set_mode(0o755);
    std::fs::set_permissions(p, perm)?;
    Ok(())
}

fn current_binary_path() -> Result<PathBuf> {
    std::env::current_exe().context("introuvable : binaire courant")
}

/// Pose tous les fichiers d'intégration. Idempotent.
pub fn install() -> Result<()> {
    std::fs::create_dir_all(bin_dir()).context("création ~/.local/bin")?;
    std::fs::create_dir_all(apps_dir()).context("création ~/.local/share/applications")?;
    std::fs::create_dir_all(icons_dir()).context("création répertoire icônes")?;

    // Lien symbolique vers le binaire courant
    let target = current_binary_path()?;
    let link = binary_symlink();
    let _ = std::fs::remove_file(&link);
    std::os::unix::fs::symlink(&target, &link).context("création du symlink")?;

    // Icône
    std::fs::write(icon_file(), ICON_SVG).context("écriture de l'icône")?;

    // Script CLI uninstall
    let uninst = format!(r#"#!/usr/bin/env bash
# Désinstalle Session Timeline (CLI). Pour la version graphique : {gui}
exec "{gui}" "$@"
"#, gui = uninstall_gui().display());
    std::fs::write(uninstall_script(), uninst).context("écriture script uninstall")?;
    make_executable(&uninstall_script())?;

    // Wrapper GUI uninstall (zenity)
    let gui_script = format!(r##"#!/usr/bin/env bash
# Désinstalle Session Timeline avec confirmation graphique.
set -u

ZENITY="$(command -v zenity || true)"
KDIALOG="$(command -v kdialog || true)"
NOTIFY="$(command -v notify-send || true)"

ask() {{
  if [ -n "$ZENITY" ]; then
    zenity --question --no-wrap --title="Désinstaller {app}" \
      --text="Voulez-vous vraiment désinstaller {app} ?\n\nLe daemon de suivi (s'il est installé) sera également arrêté."
  elif [ -n "$KDIALOG" ]; then
    kdialog --yesno "Voulez-vous vraiment désinstaller {app} ?"
  else
    return 0
  fi
}}

inform() {{
  if [ -n "$ZENITY" ]; then
    zenity --info --no-wrap --title="Désinstallation terminée" --text="$1"
  elif [ -n "$KDIALOG" ]; then
    kdialog --msgbox "$1"
  elif [ -n "$NOTIFY" ]; then
    notify-send "{app}" "$1"
  fi
}}

if ask; then
  systemctl --user disable --now screen-state-tracker.service 2>/dev/null || true
  rm -f "$HOME/.config/systemd/user/screen-state-tracker.service"
  rm -f "$HOME/.local/bin/screen-state-tracker"
  systemctl --user daemon-reload 2>/dev/null || true

  rm -f "{desktop}"
  rm -f "{uninst_desktop}"
  rm -f "{icon}"
  rm -f "{symlink}"
  rm -f "{uninst_script}"

  update-desktop-database "$HOME/.local/share/applications/" 2>/dev/null || true
  gtk-update-icon-cache "$HOME/.local/share/icons/hicolor" 2>/dev/null || true

  inform "{app} a été désinstallé."
  rm -f "$0"
fi
"##,
        app = APP_NAME,
        desktop = desktop_file().display(),
        uninst_desktop = uninstall_desktop().display(),
        icon = icon_file().display(),
        symlink = binary_symlink().display(),
        uninst_script = uninstall_script().display(),
    );
    std::fs::write(uninstall_gui(), gui_script).context("écriture wrapper GUI")?;
    make_executable(&uninstall_gui())?;

    // .desktop principal
    let desktop_main = format!("[Desktop Entry]\n\
Type=Application\n\
Name={app}\n\
Comment=Visualisation de l'historique d'utilisation du système\n\
Exec={bin}\n\
Icon={icon_id}\n\
Categories=System;Utility;Monitor;\n\
Terminal=false\n\
StartupNotify=true\n\
StartupWMClass={icon_id}\n\
", app = APP_NAME, bin = binary_symlink().display(), icon_id = APP_ID);
    std::fs::write(desktop_file(), desktop_main).context("écriture .desktop principal")?;

    // .desktop uninstaller
    let desktop_uninst = format!("[Desktop Entry]\n\
Type=Application\n\
Name=Désinstaller {app}\n\
Comment=Retire {app} du menu système\n\
Exec={gui}\n\
Icon=edit-delete\n\
Categories=System;Settings;\n\
Terminal=false\n\
", app = APP_NAME, gui = uninstall_gui().display());
    std::fs::write(uninstall_desktop(), desktop_uninst).context("écriture .desktop uninstaller")?;

    // Refresh des bases (best-effort, lent)
    let _ = Command::new("update-desktop-database").arg(apps_dir()).status();
    let _ = Command::new("gtk-update-icon-cache").arg(home().join(".local/share/icons/hicolor")).status();

    Ok(())
}

/// Retire tous les fichiers posés par `install`.
pub fn uninstall() -> Result<()> {
    let _ = std::fs::remove_file(desktop_file());
    let _ = std::fs::remove_file(uninstall_desktop());
    let _ = std::fs::remove_file(icon_file());
    let _ = std::fs::remove_file(binary_symlink());
    let _ = std::fs::remove_file(uninstall_script());
    let _ = std::fs::remove_file(uninstall_gui());
    let _ = Command::new("update-desktop-database").arg(apps_dir()).status();
    let _ = Command::new("gtk-update-icon-cache").arg(home().join(".local/share/icons/hicolor")).status();
    Ok(())
}

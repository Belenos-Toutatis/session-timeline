# Session Timeline

> 🇩🇪 **Deutsch** · 🇬🇧 [English](README.md) · 🇫🇷 [Français](README.fr.md) · 🇪🇸 [Español](README.es.md)
>
> Die Anwendung selbst ist in **30 Sprachen** verfügbar (siehe Werkzeuge → Sprache).

**Sehen Sie auf einen Blick, wann Ihr Computer tatsächlich genutzt wurde.**

Session Timeline zeigt den jüngsten Verlauf Ihres Linux/GNOME-Computers auf einer interaktiven horizontalen Zeitleiste an: wann er eingeschaltet war, wann Ihre Benutzersitzungen geöffnet waren und wann Ihr Bildschirm aktiv oder im Ruhezustand war.

Praktisch zur Beantwortung von Fragen wie:
- *„Um wie viel Uhr habe ich meinen Computer letzten Freitag gesperrt?"*
- *„Wie viele Stunden wurde mein PC diese Woche tatsächlich genutzt?"*
- *„Hat mein Computer in der Nacht neu gestartet?"*
- *„Wann wurde meine Sitzung gestern Morgen entsperrt?"*

Die Daten stammen aus `journalctl` (keine Telemetrie, kein Netzwerk — alles bleibt auf Ihrem Rechner).

<p align="center">
  <img src="assets/screenshot.png" alt="Session Timeline — interaktive Zeitleiste mit Stromversorgung, Sitzungen und Bildschirm über den letzten Monat">
</p>

## Funktionen

- **Drei parallele Spuren**: Strom an/aus, Benutzersitzung(en) offen/geschlossen/gesperrt, Bildschirm aktiv/Ruhezustand
- **Interaktive Zeitleiste**: Mausrad-Zoom auf den Zeiger zentriert, Klicken-und-Ziehen zum Verschieben, anpassungsfähige Zeitachse (Stunden → Wochen → Monate)
- **Aufschlüsselung pro Benutzer** der aktiven Sitzungsdauern
- **Eingebautes Statistikfenster**: Gesamtzeit pro Zustand, Prozentsätze, Zähler
- **Optionaler Begleitdaemon** für detaillierte Bildschirm-Sperr/Entsperr- und Ruhezustandsereignisse
- **CSV-Export** aller Ereignisse
- **Native GNOME-Integration**: erscheint im Aktivitäten-Menü, kein Terminal nötig
- **Mehrsprachige Oberfläche**: 30 Sprachen (Werkzeuge → Sprache)

## Installation

### Option 1 — `.deb`-Paket (Ubuntu / Debian / Mint / PopOS)

Laden Sie `session-timeline_<version>_amd64.deb` aus den [Releases](../../releases) herunter, dann:

```bash
sudo apt install ./session-timeline_0.1.0-1_amd64.deb
```

Oder doppelklicken Sie das `.deb` aus Ihrem Dateimanager — GNOME Software erledigt die Installation.

Die Anwendung erscheint direkt im **Aktivitäten**-Menü. Zum Deinstallieren: `sudo apt remove session-timeline`.

### Option 2 — AppImage (jede Linux-Distribution)

Laden Sie `Session_Timeline-x86_64.AppImage` aus den [Releases](../../releases) herunter, dann:

```bash
chmod +x Session_Timeline-x86_64.AppImage
./Session_Timeline-x86_64.AppImage
```

Keine Systeminstallation nötig; die AppImage läuft an Ort und Stelle.

### Option 3 — Aus dem Quellcode kompilieren

Erfordert [Rust](https://rustup.rs/) installiert.

```bash
git clone https://github.com/Belenos-Toutatis/session-timeline.git
cd session-timeline
./launch.sh        # kompiliert und startet
# oder:
./install.sh       # kompiliert + installiert das Symbol im Aktivitäten-Menü
```

## Optionaler Begleitdaemon

Ein kleiner Daemon (`screen-state-tracker`) wird über das Menü **Werkzeuge → Daemon installieren** installiert. Er hört auf GNOMEs DBus-Signale und zeichnet Sperr-/Entsperr- und Bildschirm-Ruhezustands-Ereignisse im System-Journal auf, was die Zeitleiste danach viel präziser macht.

Der Daemon startet automatisch mit jeder Sitzungseröffnung.

## Tastenkürzel

- **Mausrad** — Zoom zentriert auf den Zeiger
- **Klicken-und-Ziehen** — Zeitleiste horizontal verschieben
- **F11** — Vollbild (umschalten)
- **Ctrl+M** — Fenster maximieren (umschalten)
- **Ctrl+R** — Daten neu laden
- **Ctrl+E** — Ereignisse als CSV exportieren
- **0** — Ansicht an den Zeitbereich anpassen

## Systemabhängigkeiten

Standardmäßig auf Ubuntu/GNOME vorinstalliert (das `.deb` installiert sie automatisch falls fehlend):
- `dbus-monitor`, `systemd-cat`, `journalctl` — für den optionalen Daemon
- `zenity` — für den grafischen Deinstallationsdialog
- `pkexec` (oder `policykit-1` auf älteren Distributionen) — für Aktionen, die erhöhte Berechtigungen erfordern
- `fonts-dejavu-core` — Anzeigeschriftart

Optional:
- `openrazer-daemon` — liefert zusätzliche Bildschirmereignisse, falls Sie ein Razer-Gerät haben

## Verteilungspakete bauen

```bash
./dist/build-packages.sh
```

## Lizenz

MIT — siehe [LICENSE](LICENSE).

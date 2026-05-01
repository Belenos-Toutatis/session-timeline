# Session Timeline

Visualisation graphique de l'historique d'utilisation d'un ordinateur Linux/GNOME : alimentation, sessions utilisateur, état de l'écran (actif / veille), verrouillages.

![App](assets/session-timeline.svg)

## Installation

### Option 1 — Paquet `.deb` (Ubuntu / Debian / Mint / PopOS)

Téléchargez `session-timeline_<version>_amd64.deb` depuis les releases puis :

```bash
sudo apt install ./session-timeline_0.1.0-1_amd64.deb
```

Ou double-cliquez sur le `.deb` depuis votre navigateur de fichiers — le centre de logiciels GNOME prend la suite.

L'application apparaît directement dans le menu **Activités**. Désinstallation : `sudo apt remove session-timeline` (ou via le centre de logiciels).

### Option 2 — AppImage (toutes distros Linux)

Téléchargez `Session_Timeline-x86_64.AppImage` depuis les releases puis :

```bash
chmod +x Session_Timeline-x86_64.AppImage
./Session_Timeline-x86_64.AppImage
```

Aucune installation système, l'AppImage tourne en place. Pour l'intégrer au menu Activités, utilise un outil comme [AppImageLauncher](https://github.com/TheAssassin/AppImageLauncher) ou utilise le menu Outils → Intégration au menu système depuis l'app.

### Option 3 — Compilation depuis les sources

Nécessite [Rust](https://rustup.rs/) installé.

```bash
git clone https://github.com/<user>/session-timeline.git
cd session-timeline
./launch.sh        # compile et lance
# ou :
./install.sh       # compile + installe l'icône dans le menu Activités
```

## Daemon de suivi optionnel

Un petit daemon (`screen-state-tracker`) s'installe via le menu Outils → « Installer le daemon ». Il enregistre dans le journal système les événements de verrouillage / déverrouillage et les mises en veille de l'écran, ce qui rend la timeline beaucoup plus précise pour le futur.

Le daemon démarre automatiquement à chaque ouverture de session. Désinstallable depuis le même menu.

## Usage

- **Molette** : zoom centré sur le pointeur
- **Clic-glisser** : déplacer la timeline horizontalement
- **F11** : plein écran (toggle)
- **Ctrl+M** : maximiser la fenêtre
- **Ctrl+R** : recharger les données
- **Ctrl+E** : exporter les événements en CSV
- **0** : ajuster la vue à la fenêtre

## Dépendances système

Pré-installées par défaut sur Ubuntu/GNOME (Le `.deb` les installe automatiquement si manquantes) :
- `dbus-monitor`, `systemd-cat`, `journalctl` — pour le daemon optionnel
- `zenity` — pour le dialogue de désinstallation graphique
- `policykit-1` — pour les actions nécessitant une élévation de privilèges
- `fonts-dejavu-core` — police d'affichage

Optionnel :
- `openrazer-daemon` — fournit en bonus des événements écran si tu as un périphérique Razer

## Construire les paquets de distribution

```bash
./dist/build-packages.sh
# → produit dist/session-timeline_<version>_amd64.deb
# → produit dist/Session_Timeline-x86_64.AppImage
```

## Licence

MIT — voir [LICENSE](LICENSE).
# session-timeline

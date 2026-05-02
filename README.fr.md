# Session Timeline

> 🇫🇷 **Français** · 🇬🇧 [English](README.md) · 🇪🇸 [Español](README.es.md) · 🇩🇪 [Deutsch](README.de.md)
>
> L'application est disponible en **30 langues** (voir Outils → Langue).

**Voyez, en un coup d'œil, à quels moments votre ordinateur a réellement été utilisé.**

Session Timeline affiche l'historique récent de votre ordinateur Linux/GNOME sur une chronologie horizontale interactive : quand il était allumé, quand vos sessions utilisateur étaient ouvertes, et quand votre écran était actif ou en veille.

Pratique pour répondre à des questions comme :
- *« À quelle heure ai-je verrouillé mon ordinateur vendredi dernier ? »*
- *« Combien d'heures mon PC a-t-il vraiment été utilisé cette semaine ? »*
- *« Mon ordinateur a-t-il redémarré pendant la nuit ? »*
- *« Quand ma session a-t-elle été déverrouillée hier matin ? »*

Les données proviennent de `journalctl` (pas de télémétrie, pas de réseau — tout reste sur votre machine).

<p align="center">
  <img src="assets/screenshot.png" alt="Session Timeline — frise interactive montrant l'alimentation, les sessions et l'écran sur le dernier mois">
</p>

## Fonctionnalités

- **Trois pistes parallèles** : alimentation on/off, session(s) utilisateur ouverte/fermée/verrouillée, écran actif/en veille
- **Timeline interactive** : zoom à la molette centré sur le pointeur, clic-glisser pour déplacer, axe de temps adaptatif (heures → semaines → mois)
- **Détail par utilisateur** des durées de session actives
- **Panneau de statistiques** intégré : temps total par état, pourcentages, compteurs (démarrages, ouvertures, verrouillages, mises en veille écran)
- **Daemon compagnon optionnel** pour capter en plus les verrouillages d'écran et mises en veille
- **Export CSV** de tous les événements
- **Intégration native à GNOME** : apparaît dans le menu Activités, aucun terminal nécessaire
- **Interface multilingue** : 30 langues avec sélecteur drapeau (Outils → Langue)

## Installation

### Option 1 — Dépôt APT (Ubuntu 22.04+ / Debian 12+) — recommandé

Récupérez le paquet et les **mises à jour automatiques** en ajoutant le dépôt APT du projet :

```bash
sudo install -d -m 0755 /etc/apt/keyrings
curl -fsSL https://belenos-toutatis.github.io/session-timeline/pubkey.asc \
  | sudo gpg --dearmor -o /etc/apt/keyrings/session-timeline.gpg
echo "deb [arch=amd64 signed-by=/etc/apt/keyrings/session-timeline.gpg] https://belenos-toutatis.github.io/session-timeline stable main" \
  | sudo tee /etc/apt/sources.list.d/session-timeline.list
sudo apt update
sudo apt install session-timeline
```

### Option 2 — Paquet `.deb` autonome

Téléchargez `session-timeline_<version>_amd64.deb` depuis les [Releases](../../releases), puis :

```bash
sudo apt install ./session-timeline_<version>_amd64.deb
```

Ou double-cliquez sur le `.deb` depuis votre navigateur de fichiers — le centre de logiciels GNOME prend la suite. Désinstallation : `sudo apt remove session-timeline`.

### Option 2 — AppImage (toutes distros Linux)

Téléchargez `Session_Timeline-x86_64.AppImage` depuis les [Releases](../../releases), puis :

```bash
chmod +x Session_Timeline-x86_64.AppImage
./Session_Timeline-x86_64.AppImage
```

Aucune installation système — l'AppImage tourne en place. Pour l'intégrer au menu Activités, utilisez un outil comme [AppImageLauncher](https://github.com/TheAssassin/AppImageLauncher) ou le menu **Outils → Intégration au menu système** depuis l'app.

### Option 3 — Compilation depuis les sources

Nécessite [Rust](https://rustup.rs/) installé.

```bash
git clone https://github.com/Belenos-Toutatis/session-timeline.git
cd session-timeline
./launch.sh        # compile et lance
# ou :
./install.sh       # compile + installe l'icône dans le menu Activités
```

## Daemon compagnon optionnel

Un petit daemon (`screen-state-tracker`) s'installe via le menu **Outils → Installer le daemon**. Il écoute les signaux DBus de GNOME et enregistre les événements de verrouillage / déverrouillage d'écran et de mise en veille dans le journal système, rendant la timeline beaucoup plus précise dès lors.

Le daemon démarre automatiquement à chaque ouverture de session. Désinstallable depuis le même menu.

## Raccourcis clavier

- **Molette** : zoom centré sur le pointeur
- **Clic-glisser** : déplace la timeline horizontalement
- **F11** : bascule plein écran
- **Ctrl+M** : bascule maximisation de la fenêtre
- **Ctrl+R** : recharge les données
- **Ctrl+E** : exporte les événements en CSV
- **0** : ajuste la vue à la plage

## Dépendances système

Pré-installées par défaut sur Ubuntu/GNOME (le `.deb` les installe automatiquement si manquantes) :
- `dbus-monitor`, `systemd-cat`, `journalctl` — pour le daemon optionnel
- `zenity` — pour le dialogue de désinstallation graphique
- `pkexec` (ou `policykit-1` sur d'anciennes distributions) — pour les actions nécessitant une élévation de privilèges
- `fonts-dejavu-core` — police d'affichage

Optionnel :
- `openrazer-daemon` — fournit en bonus des événements écran si vous avez un périphérique Razer

## Construire les paquets de distribution

```bash
./dist/build-packages.sh
# → produit dist/session-timeline_<version>_amd64.deb
# → produit dist/Session_Timeline-x86_64.AppImage
```

## Licence

MIT — voir [LICENSE](LICENSE).

# Session Timeline

> 🇪🇸 **Español** · 🇬🇧 [English](README.md) · 🇫🇷 [Français](README.fr.md) · 🇩🇪 [Deutsch](README.de.md)
>
> La aplicación está disponible en **30 idiomas** (ver Herramientas → Idioma).

**Vea, de un vistazo, cuándo se ha utilizado realmente su ordenador.**

Session Timeline muestra el historial reciente de su ordenador Linux/GNOME en una línea de tiempo horizontal interactiva: cuándo estuvo encendido, cuándo estuvieron abiertas sus sesiones de usuario, y cuándo la pantalla estuvo activa o en reposo.

Útil para responder a preguntas como:
- *«¿A qué hora bloqueé mi ordenador el viernes pasado?»*
- *«¿Cuántas horas se utilizó realmente mi PC esta semana?»*
- *«¿Mi ordenador se reinició durante la noche?»*
- *«¿Cuándo se desbloqueó mi sesión ayer por la mañana?»*

Los datos provienen de `journalctl` (sin telemetría, sin red — todo permanece en su máquina).

<p align="center">
  <img src="assets/screenshot.png" alt="Session Timeline — línea de tiempo interactiva que muestra alimentación, sesiones y pantalla durante el último mes">
</p>

## Funcionalidades

- **Tres pistas paralelas**: alimentación on/off, sesión(es) de usuario abierta/cerrada/bloqueada, pantalla activa/reposo
- **Línea de tiempo interactiva**: zoom con la rueda centrado en el puntero, clic-arrastrar para mover, eje temporal adaptativo (horas → semanas → meses)
- **Detalle por usuario** de las duraciones de sesión activas
- **Panel de estadísticas** integrado: tiempo total por estado, porcentajes, contadores
- **Daemon compañero opcional** para capturar también los bloqueos de pantalla y los modos de reposo
- **Exportación CSV** de todos los eventos
- **Integración nativa con GNOME**: aparece en el menú de Actividades, sin terminal
- **Interfaz multilingüe** : 30 idiomas (Outils → Idioma)

## Instalación

### Opción 1 — Paquete `.deb` (Ubuntu / Debian / Mint / PopOS)

Descargue `session-timeline_<version>_amd64.deb` desde [Releases](../../releases), luego:

```bash
sudo apt install ./session-timeline_0.1.0-1_amd64.deb
```

O haga doble clic en el `.deb` desde su gestor de archivos — GNOME Software se encarga.

La aplicación aparece directamente en el menú **Actividades**. Para desinstalar: `sudo apt remove session-timeline`.

### Opción 2 — AppImage (cualquier distribución Linux)

Descargue `Session_Timeline-x86_64.AppImage` desde [Releases](../../releases), luego:

```bash
chmod +x Session_Timeline-x86_64.AppImage
./Session_Timeline-x86_64.AppImage
```

Sin instalación del sistema; la AppImage se ejecuta tal cual.

### Opción 3 — Compilación desde el código fuente

Requiere [Rust](https://rustup.rs/) instalado.

```bash
git clone https://github.com/Belenos-Toutatis/session-timeline.git
cd session-timeline
./launch.sh        # compila y ejecuta
# o:
./install.sh       # compila + instala el icono en el menú Actividades
```

## Daemon compañero opcional

Un pequeño daemon (`screen-state-tracker`) se instala desde el menú **Herramientas → Instalar el daemon**. Registra los eventos DBus de GNOME (bloqueo/desbloqueo y reposo de pantalla) en el journal del sistema, haciendo la línea de tiempo mucho más precisa a partir de entonces.

El daemon se inicia automáticamente con cada inicio de sesión.

## Atajos de teclado

- **Rueda del ratón** — zoom centrado en el puntero
- **Clic-arrastrar** — mover la línea de tiempo
- **F11** — pantalla completa (alternar)
- **Ctrl+M** — maximizar la ventana (alternar)
- **Ctrl+R** — recargar datos
- **Ctrl+E** — exportar eventos a CSV
- **0** — ajustar la vista al rango

## Dependencias del sistema

Preinstaladas por defecto en Ubuntu/GNOME (el `.deb` las instala automáticamente si faltan):
- `dbus-monitor`, `systemd-cat`, `journalctl` — para el daemon opcional
- `zenity` — para el diálogo gráfico de desinstalación
- `pkexec` (o `policykit-1` en distros antiguas) — para acciones que requieren elevación de privilegios
- `fonts-dejavu-core` — fuente de visualización

Opcional:
- `openrazer-daemon` — proporciona eventos de pantalla extra si tiene un dispositivo Razer

## Construir los paquetes de distribución

```bash
./dist/build-packages.sh
```

## Licencia

MIT — ver [LICENSE](LICENSE).

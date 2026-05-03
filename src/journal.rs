use crate::model::{Event, EventKind, Source};
use anyhow::{Context, Result};
use chrono::{DateTime, Local, TimeZone};
use serde_json::Value;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};

const JOURNAL_MAX_BYTES: u64 = 128 * 1024 * 1024;

/// Convertit un timestamp µs systemd en DateTime<Local>.
fn ts_us_to_local(us: i64) -> Option<DateTime<Local>> {
    let secs = us / 1_000_000;
    let nanos = ((us % 1_000_000) * 1000) as u32;
    Local.timestamp_opt(secs, nanos).single()
}

/// Spawn `cmd` et collecte la sortie JSON ligne par ligne, plafonnée à
/// `JOURNAL_MAX_BYTES`. Retourne `(values, truncated)`. Stderr est drainé en
/// parallèle pour ne pas bloquer journalctl si le pipe se remplit.
fn read_journal_capped(cmd: &mut Command) -> Result<(Vec<Value>, bool)> {
    let mut child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| "exécution journalctl")?;

    let stdout = child.stdout.take().context("stdout journalctl")?;
    let mut stderr = child.stderr.take().context("stderr journalctl")?;

    let stderr_join = std::thread::spawn(move || {
        let mut buf = String::new();
        let _ = stderr.by_ref().take(64 * 1024).read_to_string(&mut buf);
        buf
    });

    let mut reader = BufReader::new(stdout);
    let mut results = Vec::new();
    let mut buf = String::new();
    let mut bytes: u64 = 0;
    let mut truncated = false;

    loop {
        buf.clear();
        let n = reader.read_line(&mut buf).context("lecture journalctl")?;
        if n == 0 { break; }
        bytes = bytes.saturating_add(n as u64);
        if bytes > JOURNAL_MAX_BYTES {
            truncated = true;
            // Drainer pour libérer le pipe et laisser journalctl finir proprement.
            let mut sink = std::io::sink();
            let _ = std::io::copy(&mut reader, &mut sink);
            break;
        }
        if let Ok(v) = serde_json::from_str::<Value>(buf.trim()) {
            results.push(v);
        }
    }

    let status = child.wait().context("wait journalctl")?;
    let stderr_text = stderr_join.join().unwrap_or_default();

    if !status.success() && !truncated {
        anyhow::bail!("journalctl a échoué : {}", stderr_text.trim());
    }
    if truncated {
        eprintln!(
            "journalctl: sortie tronquée à {} MiB",
            JOURNAL_MAX_BYTES / (1024 * 1024)
        );
    }
    Ok((results, truncated))
}

/// Lance journalctl avec une plage de dates et des arguments additionnels.
/// Les --since/--until sont en heure locale (pas de --utc, pour éviter les décalages).
fn run_journalctl(from: &str, to: &str, extra: &[&str]) -> Result<Vec<Value>> {
    let mut cmd = Command::new("journalctl");
    cmd.arg("--since").arg(from)
        .arg("--until").arg(to)
        .arg("-o").arg("json")
        .arg("--no-pager");
    for a in extra { cmd.arg(a); }
    Ok(read_journal_capped(&mut cmd)?.0)
}

fn run_journalctl_user(from: &str, to: &str, extra: &[&str]) -> Result<Vec<Value>> {
    let mut cmd = Command::new("journalctl");
    cmd.arg("--user")
        .arg("--since").arg(from)
        .arg("--until").arg(to)
        .arg("-o").arg("json")
        .arg("--no-pager");
    for a in extra { cmd.arg(a); }
    // Le journal --user peut ne pas exister ; tolérer l'erreur silencieusement.
    Ok(read_journal_capped(&mut cmd).map(|(v, _)| v).unwrap_or_default())
}

fn extract_ts(v: &Value) -> Option<DateTime<Local>> {
    let raw = v.get("__REALTIME_TIMESTAMP")?.as_str()?;
    let us: i64 = raw.parse().ok()?;
    ts_us_to_local(us)
}

fn extract_str<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key)?.as_str()
}

pub fn list_boots(from: DateTime<Local>, to: DateTime<Local>) -> Result<Vec<(DateTime<Local>, DateTime<Local>)>> {
    let out = Command::new("journalctl")
        .args(["--list-boots", "-o", "json", "--no-pager"])
        .output()
        .context("journalctl --list-boots")?;
    if !out.status.success() {
        anyhow::bail!("--list-boots a échoué : {}", String::from_utf8_lossy(&out.stderr));
    }
    let s = String::from_utf8_lossy(&out.stdout);
    let trimmed = s.trim();
    let arr: Vec<Value> = if trimmed.starts_with('[') {
        serde_json::from_str(trimmed).unwrap_or_default()
    } else {
        s.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).collect()
    };

    let mut boots = Vec::new();
    for b in arr {
        let first_us = b.get("first_entry").and_then(|v| v.as_i64());
        let last_us = b.get("last_entry").and_then(|v| v.as_i64());
        if let (Some(fs), Some(ls)) = (first_us, last_us) {
            if let (Some(start), Some(end)) = (ts_us_to_local(fs), ts_us_to_local(ls)) {
                if end >= from && start <= to {
                    boots.push((start, end));
                }
            }
        }
    }
    boots.sort_by_key(|(s, _)| *s);
    Ok(boots)
}

/// Parse les messages systemd-logind comme :
///   "New session 44 of user ewenner."
///   "New session '2' of user 'ewenner' with class 'user' and type 'wayland'."
/// Renvoie (session_id, user).
fn parse_new_session(msg: &str) -> Option<(String, String)> {
    let mut chars = msg.split_whitespace();
    if chars.next()? != "New" { return None; }
    if chars.next()? != "session" { return None; }
    let id_token = chars.next()?;
    let id = id_token.trim_matches(|c: char| c == '\'' || c == '"' || c == '.' );
    if chars.next()? != "of" { return None; }
    if chars.next()? != "user" { return None; }
    let user_token = chars.next()?;
    let user = user_token.trim_matches(|c: char| c == '\'' || c == '"' || c == '.' );
    if id.is_empty() || user.is_empty() { return None; }
    Some((id.to_string(), user.to_string()))
}

/// Parse "Session 2 logged out. Waiting for processes to exit." → "2"
fn parse_session_logout(msg: &str) -> Option<String> {
    let mut chars = msg.split_whitespace();
    if chars.next()? != "Session" { return None; }
    let id_token = chars.next()?;
    let id = id_token.trim_matches(|c: char| c == '\'' || c == '"' || c == '.' );
    // S'assurer que la suite contient "logged out"
    let rest: Vec<&str> = chars.collect();
    let joined = rest.join(" ");
    if !joined.starts_with("logged out") { return None; }
    if id.is_empty() { None } else { Some(id.to_string()) }
}

/// Parse "Removed session 1." → "1"
fn parse_removed_session(msg: &str) -> Option<String> {
    let mut chars = msg.split_whitespace();
    if chars.next()? != "Removed" { return None; }
    if chars.next()? != "session" { return None; }
    let id_token = chars.next()?;
    let id = id_token.trim_matches(|c: char| c == '\'' || c == '"' || c == '.' );
    if id.is_empty() { None } else { Some(id.to_string()) }
}

/// Récupère les événements de logind (sessions, reboot, shutdown) — incluant gdm-greeter
/// pour que la corrélation par session_id fonctionne. Le filtrage (greeter/user) se fait
/// dans timeline.rs en fonction du champ user.
pub fn fetch_logind_events(from: DateTime<Local>, to: DateTime<Local>) -> Result<Vec<Event>> {
    let from_s = from.format("%Y-%m-%d %H:%M:%S").to_string();
    let to_s = to.format("%Y-%m-%d %H:%M:%S").to_string();
    let entries = run_journalctl(&from_s, &to_s, &["_COMM=systemd-logind"])?;

    let mut events = Vec::new();
    for v in entries {
        let Some(ts) = extract_ts(&v) else { continue };
        let Some(msg) = extract_str(&v, "MESSAGE") else { continue };
        if ts < from || ts > to { continue; }

        if let Some((id, user)) = parse_new_session(msg) {
            events.push(Event {
                timestamp: ts,
                kind: EventKind::SessionOpen,
                source: Source::Journalctl,
                user: Some(user),
                session_id: Some(id),
                message: msg.to_string(),
            });
        } else if let Some(id) = parse_session_logout(msg) {
            events.push(Event {
                timestamp: ts,
                kind: EventKind::SessionClose,
                source: Source::Journalctl,
                user: None,
                session_id: Some(id),
                message: msg.to_string(),
            });
        } else if let Some(id) = parse_removed_session(msg) {
            // "Removed session" arrive juste après "logged out" : on l'utilise comme
            // marqueur de fermeture de secours si on n'a pas vu le "logged out"
            events.push(Event {
                timestamp: ts,
                kind: EventKind::SessionClose,
                source: Source::Journalctl,
                user: None,
                session_id: Some(id),
                message: msg.to_string(),
            });
        } else {
            let lower = msg.to_ascii_lowercase();
            if lower.contains("system is rebooting") {
                events.push(Event {
                    timestamp: ts, kind: EventKind::Reboot, source: Source::Journalctl,
                    user: None, session_id: None, message: msg.to_string(),
                });
            } else if lower.contains("system is powering down")
                   || lower.contains("system is shutting down")
                   || lower.contains("system is halting")
            {
                events.push(Event {
                    timestamp: ts, kind: EventKind::Shutdown, source: Source::Journalctl,
                    user: None, session_id: None, message: msg.to_string(),
                });
            }
        }
    }
    Ok(events)
}

pub fn fetch_openrazer_events(from: DateTime<Local>, to: DateTime<Local>) -> Result<Vec<Event>> {
    let from_s = from.format("%Y-%m-%d %H:%M:%S").to_string();
    let to_s = to.format("%Y-%m-%d %H:%M:%S").to_string();
    // _COMM est tronqué à 15 caractères par le noyau Linux : "openrazer-daemon" → "openrazer-daemo".
    // On essaie les deux pour rester portable.
    let mut entries = run_journalctl(&from_s, &to_s, &["_COMM=openrazer-daemo"])?;
    if entries.is_empty() {
        entries = run_journalctl(&from_s, &to_s, &["_COMM=openrazer-daemon"])?;
    }

    let mut events = Vec::new();
    for v in entries {
        let Some(ts) = extract_ts(&v) else { continue };
        let Some(msg) = extract_str(&v, "MESSAGE") else { continue };
        if ts < from || ts > to { continue; }

        if msg.contains("Suspending Razer") {
            events.push(Event {
                timestamp: ts, kind: EventKind::ScreenSleep, source: Source::OpenRazer,
                user: None, session_id: None, message: msg.to_string(),
            });
        } else if msg.contains("Resuming Razer") {
            events.push(Event {
                timestamp: ts, kind: EventKind::ScreenWake, source: Source::OpenRazer,
                user: None, session_id: None, message: msg.to_string(),
            });
        }
    }
    Ok(events)
}

pub fn fetch_tracker_events(from: DateTime<Local>, to: DateTime<Local>) -> Result<Vec<Event>> {
    let from_s = from.format("%Y-%m-%d %H:%M:%S").to_string();
    let to_s = to.format("%Y-%m-%d %H:%M:%S").to_string();
    let entries = run_journalctl_user(&from_s, &to_s, &["-t", "screen-tracker"])?;

    let mut events = Vec::new();
    for v in entries {
        let Some(ts) = extract_ts(&v) else { continue };
        let Some(msg) = extract_str(&v, "MESSAGE") else { continue };
        if ts < from || ts > to { continue; }

        let kind = if msg.starts_with("ECRAN_VEILLE") {
            EventKind::ScreenSleep
        } else if msg.starts_with("ECRAN_REVEIL") {
            EventKind::ScreenWake
        } else if msg.starts_with("SESSION_LOCK") {
            EventKind::SessionLock
        } else if msg.starts_with("SESSION_UNLOCK") {
            EventKind::SessionUnlock
        } else if msg.starts_with("SYSTEM_SUSPEND") {
            EventKind::SystemSuspend
        } else if msg.starts_with("SYSTEM_RESUME") {
            EventKind::SystemResume
        } else { continue; };

        events.push(Event {
            timestamp: ts, kind, source: Source::ScreenTracker,
            user: None, session_id: None, message: msg.to_string(),
        });
    }
    Ok(events)
}

/// Simule l'état des sessions logind en lisant TOUS les événements antérieurs à `at`.
/// Renvoie le mapping `session_id → user` des sessions qui étaient ouvertes juste avant `at`.
/// Permet de connaître l'utilisateur déjà loggué au début de la fenêtre, même s'il n'y a aucun
/// événement de session dans la fenêtre elle-même.
pub fn find_open_sessions_at(at: DateTime<Local>) -> HashMap<String, String> {
    // journalctl émet oldest-first ; un buffer plafonné jetterait justement
    // les événements de fermeture les plus récents (Removed session, logged
    // out, system is rebooting), laissant des sessions fantômes dans la
    // table. On streame donc directement dans la machine à états : la
    // mémoire reste en O(open_sessions), pas O(events).
    let since = at - chrono::Duration::days(90);
    let from_s = since.format("%Y-%m-%d %H:%M:%S").to_string();
    let to_s = at.format("%Y-%m-%d %H:%M:%S").to_string();

    let mut active: HashMap<String, String> = HashMap::new();

    let child = Command::new("journalctl")
        .args([
            "--since", &from_s,
            "--until", &to_s,
            "-o", "json", "--no-pager",
            "_COMM=systemd-logind",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else { return active; };
    let Some(stdout) = child.stdout.take() else {
        let _ = child.wait();
        return active;
    };

    let reader = BufReader::new(stdout);
    for line in reader.lines() {
        let Ok(line) = line else { break };
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        let Some(msg) = v.get("MESSAGE").and_then(|x| x.as_str()) else { continue };

        if let Some((id, user)) = parse_new_session(msg) {
            active.insert(id, user);
        } else if let Some(id) = parse_session_logout(msg) {
            active.remove(&id);
        } else if let Some(id) = parse_removed_session(msg) {
            active.remove(&id);
        } else {
            let lower = msg.to_ascii_lowercase();
            if lower.contains("system is rebooting")
                || lower.contains("system is powering down")
                || lower.contains("system is shutting down")
                || lower.contains("system is halting")
            {
                active.clear();
            }
        }
    }
    let _ = child.wait();
    active
}

/// Récupère tous les événements de la fenêtre demandée, triés.
/// Pas de dédup global : la corrélation se fait par session_id dans le builder de segments.
pub fn fetch_all_events(from: DateTime<Local>, to: DateTime<Local>) -> Result<Vec<Event>> {
    let mut all = Vec::new();
    all.extend(fetch_logind_events(from, to)?);
    all.extend(fetch_openrazer_events(from, to)?);
    if let Ok(t) = fetch_tracker_events(from, to) { all.extend(t); }

    all.sort_by_key(|e| e.timestamp);

    // Dédup spécifique : pour les paires (kind, session_id), garder le 1er à <2 s d'intervalle.
    // Pour les événements sans session_id, dédup par kind seul si <2 s.
    let mut deduped: Vec<Event> = Vec::with_capacity(all.len());
    for e in all {
        let dup = deduped.last().map_or(false, |last| {
            if last.kind != e.kind { return false; }
            if (e.timestamp - last.timestamp).num_seconds().abs() >= 2 { return false; }
            // Si les deux ont un session_id, ils doivent matcher
            match (&last.session_id, &e.session_id) {
                (Some(a), Some(b)) => a == b,
                _ => true,
            }
        });
        if !dup { deduped.push(e); }
    }
    Ok(deduped)
}

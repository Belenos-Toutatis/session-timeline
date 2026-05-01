use crate::model::{Event, EventKind, Segment, SegmentState, Track};
use chrono::{DateTime, Local};
use std::collections::HashMap;

pub fn build_segments(
    events: &[Event],
    boots: &[(DateTime<Local>, DateTime<Local>)],
    prior_active: &HashMap<String, String>,
    from: DateTime<Local>,
    to: DateTime<Local>,
) -> Vec<Segment> {
    let power = build_power_segments(boots, from, to);
    let session_raw = build_session_segments(events, prior_active, from, to);
    let screen_raw = build_screen_segments(events, from, to);

    // Cohérence : Session et Écran sont Unknown quand le PC est éteint.
    let on_intervals: Vec<(DateTime<Local>, DateTime<Local>)> = power.iter()
        .filter(|s| matches!(s.state, SegmentState::PowerOn))
        .map(|s| (s.start, s.end))
        .collect();
    let session = restrict_to_intervals(&session_raw, &on_intervals);

    // Cohérence : Écran est Unknown quand aucune session réelle n'est ouverte.
    let session_open: Vec<(DateTime<Local>, DateTime<Local>)> = session.iter()
        .filter(|s| matches!(s.state, SegmentState::SessionOpen(_) | SegmentState::SessionLocked(_)))
        .map(|s| (s.start, s.end))
        .collect();
    let screen_in_power = restrict_to_intervals(&screen_raw, &on_intervals);
    let screen = restrict_to_intervals(&screen_in_power, &session_open);

    let mut all = power;
    all.extend(session);
    all.extend(screen);
    all
}

fn build_power_segments(
    boots: &[(DateTime<Local>, DateTime<Local>)],
    from: DateTime<Local>,
    to: DateTime<Local>,
) -> Vec<Segment> {
    let mut segs = Vec::new();
    let mut cursor = from;
    for (b_start, b_end) in boots {
        let s = (*b_start).max(from);
        let e = (*b_end).min(to);
        if s > to { break; }
        if cursor < s {
            segs.push(Segment {
                track: Track::Power, start: cursor, end: s,
                state: SegmentState::PowerOff,
            });
        }
        if e > s {
            segs.push(Segment {
                track: Track::Power, start: s, end: e,
                state: SegmentState::PowerOn,
            });
            cursor = e;
        }
    }
    if cursor < to {
        segs.push(Segment {
            track: Track::Power, start: cursor, end: to,
            state: SegmentState::PowerOff,
        });
    }
    segs
}

fn is_real_user(user: &str) -> bool {
    !matches!(user, "gdm-greeter" | "sddm-greeter" | "lightdm" | "gdm" | "lightdm-greeter")
}

fn first_real_user(active: &HashMap<String, String>) -> Option<String> {
    let mut users: Vec<&String> = active.values().filter(|u| is_real_user(u)).collect();
    users.sort();
    users.first().map(|s| (*s).clone())
}

fn visual_session_state(active: &HashMap<String, String>, locked: bool) -> SegmentState {
    match first_real_user(active) {
        Some(u) if locked => SegmentState::SessionLocked(u),
        Some(u) => SegmentState::SessionOpen(u),
        None => SegmentState::SessionClosed,
    }
}

fn build_session_segments(
    events: &[Event],
    prior_active: &HashMap<String, String>,
    from: DateTime<Local>, to: DateTime<Local>,
) -> Vec<Segment> {
    // Initialise l'état avec les sessions déjà ouvertes au moment de `from`.
    // Cela couvre AUSSI le cas où aucune fermeture n'a lieu dans la fenêtre.
    let mut active: HashMap<String, String> = prior_active.clone();
    let mut locked = false;

    let session_evs: Vec<&Event> = events.iter()
        .filter(|e| matches!(
            e.kind,
            EventKind::SessionOpen | EventKind::SessionClose
                | EventKind::SessionLock | EventKind::SessionUnlock
        ))
        .collect();

    let mut segs: Vec<Segment> = Vec::new();
    let mut cursor = from;
    let mut current_state = visual_session_state(&active, locked);

    for ev in &session_evs {
        match ev.kind {
            EventKind::SessionOpen => {
                if let Some(id) = &ev.session_id {
                    let user = ev.user.clone().unwrap_or_else(|| "?".into());
                    active.insert(id.clone(), user);
                }
            }
            EventKind::SessionClose => {
                if let Some(id) = &ev.session_id {
                    active.remove(id);
                }
            }
            EventKind::SessionLock => { locked = true; }
            EventKind::SessionUnlock => { locked = false; }
            _ => continue,
        }

        let new_state = visual_session_state(&active, locked);
        if new_state != current_state && ev.timestamp > cursor {
            segs.push(Segment {
                track: Track::Session, start: cursor, end: ev.timestamp,
                state: current_state.clone(),
            });
            cursor = ev.timestamp;
            current_state = new_state;
        } else if new_state != current_state {
            current_state = new_state;
        }
    }

    if cursor < to {
        segs.push(Segment { track: Track::Session, start: cursor, end: to, state: current_state });
    }
    segs
}

fn build_screen_segments(events: &[Event], from: DateTime<Local>, to: DateTime<Local>) -> Vec<Segment> {
    let screen_evs: Vec<&Event> = events.iter()
        .filter(|e| matches!(e.kind, EventKind::ScreenSleep | EventKind::ScreenWake))
        .collect();

    if screen_evs.is_empty() {
        return vec![Segment { track: Track::Screen, start: from, end: to, state: SegmentState::Unknown }];
    }

    let mut segs = Vec::new();
    let first = screen_evs[0];
    if first.timestamp > from {
        segs.push(Segment {
            track: Track::Screen, start: from, end: first.timestamp,
            state: match first.kind {
                EventKind::ScreenSleep => SegmentState::ScreenOn,
                EventKind::ScreenWake => SegmentState::ScreenOff,
                _ => SegmentState::Unknown,
            },
        });
    }
    let mut cursor = first.timestamp;
    let mut state = match first.kind {
        EventKind::ScreenSleep => SegmentState::ScreenOff,
        EventKind::ScreenWake => SegmentState::ScreenOn,
        _ => SegmentState::Unknown,
    };

    for ev in screen_evs.iter().skip(1) {
        segs.push(Segment {
            track: Track::Screen, start: cursor, end: ev.timestamp,
            state: state.clone(),
        });
        cursor = ev.timestamp;
        state = match ev.kind {
            EventKind::ScreenSleep => SegmentState::ScreenOff,
            EventKind::ScreenWake => SegmentState::ScreenOn,
            _ => state,
        };
    }
    if cursor < to {
        segs.push(Segment { track: Track::Screen, start: cursor, end: to, state });
    }
    segs
}

/// Pour chaque segment d'entrée, garde les morceaux qui chevauchent un intervalle "ok"
/// et remplace le reste par Unknown (sur la même piste).
fn restrict_to_intervals(
    segs: &[Segment],
    ok_intervals: &[(DateTime<Local>, DateTime<Local>)],
) -> Vec<Segment> {
    let mut out = Vec::new();
    for s in segs {
        let mut cursor = s.start;
        // Pour chaque intervalle ok qui croise [s.start, s.end], on garde un morceau.
        for (i_start, i_end) in ok_intervals {
            let lo = (*i_start).max(s.start);
            let hi = (*i_end).min(s.end);
            if hi <= cursor || lo >= s.end { continue; }
            if lo > cursor {
                out.push(Segment {
                    track: s.track, start: cursor, end: lo,
                    state: SegmentState::Unknown,
                });
            }
            let lo = lo.max(cursor);
            if hi > lo {
                out.push(Segment {
                    track: s.track, start: lo, end: hi,
                    state: s.state.clone(),
                });
                cursor = hi;
            }
        }
        if cursor < s.end {
            out.push(Segment {
                track: s.track, start: cursor, end: s.end,
                state: SegmentState::Unknown,
            });
        }
    }
    // Fusion des Unknown adjacents pour éviter les zébrures
    let mut merged: Vec<Segment> = Vec::with_capacity(out.len());
    for s in out {
        if let Some(last) = merged.last_mut() {
            if last.track == s.track && last.state == s.state && last.end == s.start {
                last.end = s.end;
                continue;
            }
        }
        merged.push(s);
    }
    merged
}

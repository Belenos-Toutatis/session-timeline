use session_timeline::journal;
use chrono::{Local, TimeZone};

fn main() -> anyhow::Result<()> {
    let from = Local.with_ymd_and_hms(2026, 4, 30, 0, 0, 0).unwrap();
    let to = Local.with_ymd_and_hms(2026, 5, 1, 23, 59, 59).unwrap();

    println!("=== Boots ===");
    let boots = journal::list_boots(from, to)?;
    for (s, e) in &boots {
        println!("  {} → {}", s.format("%Y-%m-%d %H:%M:%S"), e.format("%Y-%m-%d %H:%M:%S"));
    }

    println!("\n=== Tous les événements (après dédup) ===");
    let events = journal::fetch_all_events(from, to)?;
    for e in &events {
        let user = e.user.as_deref().unwrap_or("-");
        let id = e.session_id.as_deref().unwrap_or("-");
        println!(
            "  {}  [{:?}]  user={:6}  id={:>4}  src={}",
            e.timestamp.format("%Y-%m-%d %H:%M:%S"),
            e.kind, user, id, e.source.label()
        );
    }

    println!("\n=== Total : {} événements ===", events.len());
    Ok(())
}

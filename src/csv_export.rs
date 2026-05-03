use crate::model::Event;
use anyhow::{Context, Result};
use std::borrow::Cow;
use std::path::Path;

// CWE-1236 : un MESSAGE journalctl commençant par `=`/`+`/`-`/`@` est
// interprété comme une formule par Excel/LibreOffice. Préfixer par `'` la
// désactive sans la masquer.
fn defang_csv(s: &str) -> Cow<'_, str> {
    match s.chars().next() {
        Some('=' | '+' | '-' | '@' | '\t' | '\r') => format!("'{}", s).into(),
        _ => Cow::Borrowed(s),
    }
}

pub fn export_events(path: &Path, events: &[Event]) -> Result<()> {
    let mut wtr = csv::WriterBuilder::new()
        .delimiter(b',')
        .from_path(path)
        .with_context(|| format!("ouverture {}", path.display()))?;

    wtr.write_record(["timestamp", "date", "heure", "type", "source", "utilisateur", "session_id", "message"])?;
    for e in events {
        let ts = e.timestamp.format("%Y-%m-%dT%H:%M:%S%:z").to_string();
        let date = e.timestamp.format("%Y-%m-%d").to_string();
        let heure = e.timestamp.format("%H:%M:%S").to_string();
        let user = defang_csv(e.user.as_deref().unwrap_or(""));
        let sid = defang_csv(e.session_id.as_deref().unwrap_or(""));
        let msg = defang_csv(&e.message);
        wtr.write_record([
            ts.as_str(),
            date.as_str(),
            heure.as_str(),
            e.kind.label_en(),
            e.source.label(),
            user.as_ref(),
            sid.as_ref(),
            msg.as_ref(),
        ])?;
    }
    wtr.flush()?;
    Ok(())
}

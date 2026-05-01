use crate::model::Event;
use anyhow::{Context, Result};
use std::path::Path;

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
        wtr.write_record([
            ts.as_str(),
            date.as_str(),
            heure.as_str(),
            e.kind.label_en(),
            e.source.label(),
            e.user.as_deref().unwrap_or(""),
            e.session_id.as_deref().unwrap_or(""),
            e.message.as_str(),
        ])?;
    }
    wtr.flush()?;
    Ok(())
}

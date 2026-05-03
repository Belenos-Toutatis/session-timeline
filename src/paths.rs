use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};

// $HOME non validé. À utiliser pour des opérations en lecture seule
// (existence de fichier, status). Toute écriture ou interpolation dans un
// script doit passer par `validated_home()` au préalable.
pub fn home() -> PathBuf {
    std::env::var("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/root"))
}

pub fn validated_home() -> Result<PathBuf> {
    let h = std::env::var("HOME").context("variable HOME non définie")?;
    if h.is_empty() {
        bail!("HOME est vide");
    }
    if !h.starts_with('/') {
        bail!("HOME n'est pas un chemin absolu : {h:?}");
    }
    if h.contains(['"', '\'', '`', '$', '\\', '\n', '\r', '\t']) {
        bail!("HOME contient des caractères non sûrs : {h:?}");
    }
    Ok(PathBuf::from(h))
}

// O_CREAT|O_EXCL ferme la course TOCTOU : si `path` existe (fichier, lien
// symbolique, lien cassé), l'ouverture échoue plutôt que d'écrire à travers
// le lien sur une cible que l'attaquant aurait pré-positionnée.
pub fn safe_write(path: &Path, content: &[u8], mode: u32) -> Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let _ = std::fs::remove_file(path);
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(path)
        .with_context(|| format!("ouverture de {}", path.display()))?;
    f.write_all(content)
        .with_context(|| format!("écriture de {}", path.display()))?;
    Ok(())
}

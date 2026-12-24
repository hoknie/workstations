use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

/// Expand a single directory into an ordered mapping. Literal includes use
/// the normal file loader. Editor sync and runtime must select the same files.
pub fn include_files(path: &Path) -> Result<Option<BTreeMap<String, PathBuf>>> {
    let Some(dir) = path.parent() else {
        return Ok(None);
    };
    if !path.as_os_str().as_encoded_bytes().contains(&b'*') {
        return Ok(None);
    }
    ensure!(
        matches!(
            path.file_name().and_then(|s| s.to_str()),
            Some("*.yaml" | "*.yml")
        ) && !dir.as_os_str().as_encoded_bytes().contains(&b'*'),
        "Expected *.yaml or *.yml in a single directory: {}",
        path.display()
    );
    let mut files = BTreeMap::new();
    for entry in fs::read_dir(dir).with_context(|| dir.display().to_string())? {
        let entry = entry?;
        let file = entry.path();
        if file.extension() != path.extension() || !entry.file_type()?.is_file() {
            continue;
        }
        let key = file
            .file_stem()
            .and_then(|s| s.to_str())
            .with_context(|| format!("Invalid YAML filename: {}", file.display()))?;
        ensure!(key != "<<", "Reserved YAML merge key: {}", file.display());
        ensure!(
            files.len() < 1024,
            "YAML include limit exceeded at {}",
            path.display()
        );
        files.insert(key.to_owned(), file);
    }
    Ok(Some(files))
}

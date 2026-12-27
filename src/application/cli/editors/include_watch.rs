use super::super::include_sync::Graph;
use anyhow::{Result, ensure};
use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    thread::sleep,
    time::Duration,
};

// Record before reading, so changes during synchronization trigger another pass.
// Directory metadata covers additions, removals and renames even for empty globs.
#[derive(Default)]
pub(in crate::cli) struct Inputs(BTreeMap<PathBuf, Option<(u64, i64, i64)>>);

impl Inputs {
    fn stamp(path: &Path) -> Option<(u64, i64, i64)> {
        let meta = fs::symlink_metadata(path).ok()?;
        Some((meta.ino(), meta.ctime(), meta.ctime_nsec()))
    }

    pub(in crate::cli) fn record(&mut self, path: &Path) {
        self.0
            .entry(path.to_owned())
            .or_insert_with(|| Self::stamp(path));
    }

    fn changed(&self) -> bool {
        self.0.iter().any(|(path, old)| Self::stamp(path) != *old)
    }

    pub(in crate::cli) fn watch(path: &Path) -> Result<()> {
        let main = path.canonicalize()?;
        let folder = main.parent().unwrap().join(".schemas");
        ensure!(
            folder.is_dir() && !folder.is_symlink(),
            super::super::include_sync::SETUP_HINT
        );
        println!("Watching {}", main.display());
        loop {
            let mut inputs = Inputs::default();
            if let Err(err) = Graph::sync_inputs(&main, &mut inputs) {
                eprintln!("Schema sync failed: {err:#}");
            }
            loop {
                sleep(Duration::from_millis(500));
                if !folder.is_dir() || folder.is_symlink() {
                    return Ok(());
                }
                if inputs.changed() {
                    break;
                }
            }
        }
    }
}

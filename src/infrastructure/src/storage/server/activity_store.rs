use anyhow::{Result, ensure};
use serde_json::Value;
use std::{
    collections::VecDeque,
    fs,
    io::{BufReader, BufWriter, ErrorKind, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::PathBuf,
    sync::Arc,
};
use uuid::Uuid;

// The caller derives this path from the workspace's private control socket.
#[derive(Clone)]
pub struct ActivityStore(pub PathBuf);

impl ActivityStore {
    pub const LIMIT: usize = 15;

    pub fn load(&self) -> Result<VecDeque<(Value, Vec<Value>)>> {
        let meta = match fs::symlink_metadata(&self.0) {
            Ok(meta) => meta,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(VecDeque::new()),
            Err(e) => return Err(e.into()),
        };
        ensure!(
            meta.is_file()
                && meta.mode() & 0o077 == 0
                && meta.uid() == unsafe { nix::libc::geteuid() },
            "expected private activity file"
        );
        let file = fs::OpenOptions::new()
            .read(true)
            .custom_flags(nix::libc::O_NOFOLLOW)
            .open(&self.0)?;
        let mut logs: VecDeque<(Value, Vec<Value>)> =
            serde_json::from_reader(BufReader::new(file))?;
        logs.truncate(Self::LIMIT);
        for (summary, events) in &mut logs {
            // The original archive stored only an operation UUID beside each log.
            if summary.is_string() {
                *summary = serde_json::json!({"id":summary, "action":"action","legacy":true});
            }
            let id = summary["id"].as_str().unwrap_or_default();
            ensure!(
                Uuid::try_parse(id).is_ok()
                    && summary["action"].is_string()
                    && events.iter().all(|e| e["type"]
                        == workspaces::SocketEvent::Progress.as_ref()
                        && e["id"] == id
                        && e["stage"].is_string()
                        && e["resource"].is_string()),
                "invalid activity log"
            );
        }
        Ok(logs)
    }

    pub fn save(&self, logs: &VecDeque<(Value, Arc<Vec<Value>>)>) -> Result<()> {
        let tmp = self.0.with_extension(Uuid::new_v4().simple().to_string());
        let file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&tmp)?;
        let result = (|| {
            let entries = logs
                .iter()
                .take(Self::LIMIT)
                .map(|(summary, events)| (summary, events.as_slice()))
                .collect::<Vec<_>>();
            let mut writer = BufWriter::new(file);
            serde_json::to_writer(&mut writer, &entries)?;
            writer.flush()?;
            writer.get_ref().sync_all()?;
            fs::rename(&tmp, &self.0)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
}

use super::LogOptions;
use anyhow::Result;
use infrastructure::environment::ContextEnv;
use std::{thread, time::Duration};
use workspaces::{Operation as Op, Resource, text};
impl LogOptions {
    // Peers expose paginated snapshots only. Read backwards to the last seen boundary.
    pub(super) fn remote_logs(
        self,
        env: &ContextEnv<'_>,
        r: &Resource,
        print: impl Fn(&str) -> Result<()>,
    ) -> Result<()> {
        let LogOptions { tail, follow } = self;
        let mut previous = Vec::<String>::new();
        let mut first = true;
        loop {
            let mut latest = Vec::new();
            let mut offset = 0u16;
            loop {
                let page = env.operate_peer(r, Op::Logs, offset)?;
                latest.extend(text(&page["output"]).lines().rev().map(String::from));
                if (first && latest.len() >= tail)
                    || (!first
                        && (previous.is_empty()
                            || latest.windows(previous.len()).any(|w| w == previous)))
                    || page["has_more"] != true
                {
                    break;
                }
                let Some(next) = offset.checked_add(100) else {
                    break;
                };
                offset = next;
            }
            let count = if first {
                tail.min(latest.len())
            } else if previous.is_empty() {
                latest.len()
            } else {
                latest
                    .windows(previous.len())
                    .position(|w| w == previous)
                    .unwrap_or(latest.len())
            };
            for line in latest[..count].iter().rev() {
                print(line)?;
            }
            if !follow {
                return Ok(());
            }
            latest.truncate(8);
            previous = latest;
            first = false;
            thread::sleep(Duration::from_secs(1));
        }
    }
}

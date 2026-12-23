use anyhow::Result;
use serde_json::Value;

use super::{Runtime, pagination::log_page};

impl Runtime<'_> {
    pub fn logs(&self, offset: u16) -> Result<Value> {
        let count = (usize::from(offset) + 101).to_string();
        let output = if self.r.placement.method == "compose" {
            self.compose(
                &["logs", "--no-color", "--timestamps", "--tail", &count],
                true,
            )?
        } else {
            let log = self.state.with_extension("log");
            if !log.try_exists()? {
                String::new()
            } else {
                self.execute(
                    vec!["tail".into(), "-n".into(), count, log.display().to_string()],
                    false,
                )?
            }
        };
        Ok(log_page(&output, offset))
    }
}

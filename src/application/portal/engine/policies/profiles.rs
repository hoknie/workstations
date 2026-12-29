use super::command_policy::CommandPolicy;
use anyhow::{Context, Result, ensure};
use portal_domain::OperationFailure::AccessDenied;
use workspaces::{Operation as Op, items, text};

impl CommandPolicy<'_> {
    pub(super) fn destination(&self) -> Result<&str> {
        let next = if matches!(self.action, Op::Profile | Op::Switch | Op::Placement) {
            let wanted = self.request["next_profile"]
                .as_str()
                .or_else(|| self.request["profile"].as_str())
                .context("missing profile")?;
            if wanted.is_empty() {
                text(&self.meta["default_profile"])
            } else {
                wanted
            }
        } else {
            self.profile
        };
        ensure!(
            next.is_empty() || items(&self.meta["profiles"]).any(|p| p == next),
            "unknown profile"
        );
        ensure!(
            self.action != Op::Switch || next != self.profile,
            "profile already active"
        );
        Ok(next)
    }

    pub(super) fn select_workspace(&self, next: &str, targets: &mut Vec<String>) -> Result<()> {
        let active = self.profile;
        ensure!(
            self.permits(active, "", self.action) && self.permits(next, "", self.action),
            AccessDenied
        );
        if self.action.is_stack() {
            for row in self.services() {
                if row["stack"] == true
                    && (self.action == Op::Stop || row["autostart"] != false)
                    && items(&row["allowed"]).any(|op| op == self.action.as_ref())
                {
                    targets.push(text(&row["name"]).into());
                }
            }
            ensure!(!targets.is_empty(), "no eligible resources");
        }
        if matches!(self.action, Op::Profile | Op::Switch) {
            for row in self.services() {
                let id = text(&row["name"]);
                ensure!(
                    self.permits(active, id, self.action) && self.permits(next, id, self.action),
                    AccessDenied
                );
                if self.action == Op::Switch {
                    ensure!(
                        self.permits(active, id, Op::Stop) && self.permits(next, id, Op::Start),
                        AccessDenied
                    );
                }
            }
        }
        Ok(())
    }
}

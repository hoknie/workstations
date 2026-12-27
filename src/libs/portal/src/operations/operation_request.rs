use anyhow::{Context, Result, ensure};
use serde_json::Value;
use workspaces::Operation;

pub struct OperationRequest<'a> {
    pub action: Operation,
    pub task: Option<&'a str>,
    pub confirmation: Option<&'a str>,
    pub force: bool,
    pub targets: usize,
}
impl<'a> OperationRequest<'a> {
    pub fn decode(request: &'a Value) -> Result<Self> {
        let action = request["action"]
            .as_str()
            .and_then(|id| id.parse().ok())
            .context("invalid operation")?;
        ensure!(
            matches!(
                action,
                Operation::Start
                    | Operation::Stop
                    | Operation::Restart
                    | Operation::ForceStop
                    | Operation::Action
                    | Operation::Profile
                    | Operation::Switch
                    | Operation::Bind
            ),
            "invalid operation"
        );
        let targets = ["names", "resources"]
            .iter()
            .filter_map(|field| request[*field].as_array())
            .map(Vec::len)
            .max()
            .unwrap_or(0);
        let single = request["resource"]
            .as_str()
            .is_some_and(|name| !name.is_empty());
        Ok(Self {
            action,
            task: request["task"].as_str(),
            confirmation: request["confirm"].as_str(),
            force: request["force"] == true,
            targets: targets.max(usize::from(single)),
        })
    }
}

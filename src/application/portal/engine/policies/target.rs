use anyhow::{Result, ensure};
use authorization::AuthorizationTarget;
use serde_json::Value;
use workspaces::Operation as Op;
use workspaces::text;

pub(in crate::portal::engine) fn names(q: &Value) -> Result<Vec<String>> {
    let mut names = Vec::new();
    if let Some(id) = q.get("resource").filter(|v| !v.is_null() && **v != "") {
        names.push(
            id.as_str()
                .ok_or_else(|| anyhow::anyhow!("invalid resource"))?
                .to_owned(),
        );
    }
    for key in ["names", "resources"] {
        if let Some(value) = q.get(key).filter(|v| !v.is_null()) {
            let targets: Vec<String> = serde_json::from_value(value.clone())?;
            if targets.is_empty() {
                continue;
            }
            ensure!(names.is_empty() || names == targets, "ambiguous selection");
            names = targets;
        }
    }
    let action = text(&q["action"]).parse::<Op>();
    ensure!(names.iter().all(|s| !s.is_empty()), "empty target");
    let expected = match action {
        Ok(Op::Start | Op::Stop | Op::Restart) => return Ok(names),
        Ok(Op::Logs | Op::Action | Op::Variables | Op::Runtime | Op::Bind | Op::ForceStop) => 1,
        Ok(Op::Status | Op::Profile | Op::Switch | Op::Placement) => 0,
        _ => anyhow::bail!("unsupported workspace operation"),
    };
    ensure!(names.len() == expected, "invalid resource selection");
    Ok(names)
}

pub(in crate::portal::engine) fn allowed(
    actor: &super::super::super::Actor,
    AuthorizationTarget {
        workspace,
        profile,
        resource: id,
    }: AuthorizationTarget<'_>,
    action: &str,
) -> bool {
    actor.allowed(workspace, profile, id, authorization::Action::View)
        && actor.allowed(workspace, profile, id, action)
        && (action != Op::ForceStop.as_ref()
            || actor.allowed(workspace, profile, id, authorization::Action::Stop))
}

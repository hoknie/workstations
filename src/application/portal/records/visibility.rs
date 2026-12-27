use super::super::Actor;
use serde_json::Value;
use workspaces::text;
pub(crate) fn permits(actor: &Actor, row: &Value, action: authorization::Action) -> bool {
    let check = |resource: &str| {
        let workspace = text(&row["workspace"]);
        let profile = text(&row["profile"]);
        let allowed = |op| {
            if profile.is_empty() {
                actor.allowed_unprofiled(workspace, resource, op)
            } else {
                actor.allowed(workspace, profile, resource, op)
            }
        };
        allowed(authorization::Action::View.as_ref()) && allowed(action.as_ref())
    };
    if let Some(names) = row["resources"].as_array()
        && !names.is_empty()
    {
        return names.iter().all(|r| check(text(r)));
    }
    check(text(&row["resource"]))
}
pub(crate) fn redact(actor: &Actor, mut row: Value) -> Value {
    let can = permits(actor, &row, authorization::Action::Output);
    if let Some(obj) = row.as_object_mut() {
        obj.remove("revision");
        obj.remove("fingerprint");
        if !can {
            obj.remove("output");
            obj.remove("result");
        }
    }
    row
}

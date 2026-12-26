use serde_json::Value;
use workspaces::strings;

pub(super) fn visible(env: &Value, key: &str) -> bool {
    !strings(&env["private"]).any(|k| k == key)
        && (env.get("public").is_none() || strings(&env["public"]).any(|k| k == key))
}

pub(super) fn operation(action: &str) -> &str {
    use workspaces::Operation;
    action
        .parse::<Operation>()
        .map(|op| <&'static str>::from(op.permission()))
        .unwrap_or(action)
}

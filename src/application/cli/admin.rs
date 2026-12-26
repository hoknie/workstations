use super::output::paint;
use anyhow::Result;
use infrastructure::providers::application_state::ApplicationState;

pub(super) async fn administer(
    station: &ApplicationState,
    path: &std::path::Path,
    args: super::admin_args::AdminArgs,
    json: bool,
) -> Result<()> {
    let super::admin_args::AdminArgs {
        task,
        name,
        grants,
        ttl_seconds,
        status_only,
    } = args;
    let list = task == "list";
    let task = if list {
        crate::cases::servers::ServerAction::Status
    } else {
        task.parse()
            .map_err(|_| workspaces::Diagnostic::invalid_admin_request())?
    };
    let mut permissions = infrastructure::storage::server::Grants::new();
    for grant in grants {
        let (resource, actions) = grant
            .split_once('=')
            .ok_or_else(|| anyhow::anyhow!("expected ID=ACTION,..."))?;
        permissions
            .entry(resource.into())
            .or_default()
            .extend(actions.split(',').map(str::to_owned));
    }
    let status = crate::cases::servers::admin(
        station,
        task,
        name.as_deref(),
        (status_only || !permissions.is_empty()).then_some(permissions),
        ttl_seconds,
    )?;
    super::serve::notify_admin(path, task).await;
    if list && json {
        let keys = ["has_token", "external", "expired", "expires_at", "tokens"];
        let tokens = keys
            .into_iter()
            .map(|k| (k.to_owned(), status[k].clone()))
            .collect::<serde_json::Map<_, _>>();
        println!("{}", serde_json::Value::Object(tokens));
    } else if json {
        println!("{status}");
    } else if let Some(key) = status["token"].as_str() {
        println!("{key}");
    } else {
        let mode = if status["enabled"] == true {
            paint("enabled", "32")
        } else {
            paint("disabled", "33")
        };
        let token = if status["external"] == true {
            "WS_PEER_KEY"
        } else if status["expired"] == true {
            "expired"
        } else if status["has_token"] == true {
            "configured"
        } else {
            "missing"
        };
        if list {
            println!("Status-only key - {token}");
        } else {
            println!("Server API - {mode}  /  Status-only key - {token}");
            if let Some(url) = status["url"].as_str() {
                println!("Endpoint     - {url}");
            }
        }
        for (name, entry) in workspaces::fields(&status["tokens"]) {
            let state = if entry["expired"] == true {
                "expired"
            } else if entry["active"] == true {
                "issued"
            } else {
                "inactive"
            };
            println!("  {name} ({state}) {}", entry["grants"]);
            if let Some(end) = entry["expires_at"].as_u64() {
                println!("    Expires (Unix seconds) - {end}");
            }
        }
    }
    Ok(())
}

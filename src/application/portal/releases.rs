use anyhow::{Context, Result, ensure};
use semver::Version;
use serde_json::{Value, json};
use std::time::Duration;

pub(super) async fn latest() -> Result<Value> {
    let release = reqwest::Client::builder()
        .user_agent("Workstation-Portal")
        .timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::none())
        .build()?
        .get("https://api.github.com/repos/hoknie/workstations/releases/latest")
        .send()
        .await?
        .error_for_status()?
        .json::<Value>()
        .await?;
    describe(env!("CARGO_PKG_VERSION"), &release)
}

fn describe(installed: &str, release: &Value) -> Result<Value> {
    let tag = release["tag_name"]
        .as_str()
        .and_then(|s| s.strip_prefix('v'))
        .context("Missing release tag")?;
    let version = Version::parse(tag)?;
    ensure!(
        version.pre.is_empty() && version.build.is_empty(),
        "Expected stable release"
    );
    Ok(json!({
        "version": tag,
        "update": version > Version::parse(installed)?,
        "published": release["published_at"].as_str(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_stable_tags_numerically() {
        let release = json!({"tag_name":"v0.10.0", "published_at":"2026-12-01T00:00:00Z"});
        let info = describe("0.9.0", &release).unwrap();
        assert_eq!(info["version"], "0.10.0");
        assert_eq!(info["published"], release["published_at"]);
        assert_eq!(info["update"], true);
        for installed in ["0.10.0", "1.0.0"] {
            assert_eq!(describe(installed, &release).unwrap()["update"], false);
        }
        for tag in ["v1.0.0-beta", "latest", "v0.1", "v1.0.0+local"] {
            assert!(describe("0.9.0", &json!({"tag_name":tag})).is_err());
        }
    }
}

use crate::{environment::DockerEndpoint, ssh::quote};

// Only emit a single, option-safe argument from the inspected Docker name.
pub(super) fn valid_name(name: &str) -> bool {
    name.as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphanumeric)
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
}

pub(super) fn docker_cli(target: Option<&str>, endpoint: &DockerEndpoint) -> Option<String> {
    let Some(target) = target else {
        return Some("docker".into());
    };
    // Compose uses SSH internally, but a copied command talks to the Engine directly.
    let host = endpoint
        .host
        .as_deref()
        .unwrap_or(target.rsplit('@').next()?);
    let host = if let Ok(ip) = host.parse::<std::net::Ipv6Addr>() {
        format!("[{ip}]")
    } else if valid_name(host) {
        host.to_owned()
    } else {
        return None;
    };
    let mut command = format!("docker -H tcp://{host}:{}", endpoint.port);
    if endpoint.tls {
        command.push_str(" --tlsverify");
        for (flag, path) in [
            ("--tlscacert", &endpoint.ca_file),
            ("--tlscert", &endpoint.cert_file),
            ("--tlskey", &endpoint.key_file),
        ] {
            if let Some(path) = path {
                // Only HOME is expanded, by the shell running the copied command.
                let argument = match path.strip_prefix("~/") {
                    Some(rest) => format!(r#""$HOME"/{}"#, quote(rest)),
                    None => quote(path),
                };
                command.push_str(&format!(" {flag}={argument}"));
            }
        }
    }
    Some(command)
}

#[cfg(test)]
mod tests {
    use super::{DockerEndpoint, docker_cli, valid_name};
    use serde_json::json;

    #[test]
    fn docker_targets_exclude_login_and_use_the_engine_tls_port() {
        let endpoint = DockerEndpoint::default();
        assert_eq!(docker_cli(None, &endpoint).as_deref(), Some("docker"));
        for (target, host) in [
            ("deploy@192.168.1.1", "192.168.1.1"),
            ("db.example.org", "db.example.org"),
            ("deploy@2001:db8::1", "[2001:db8::1]"),
        ] {
            assert_eq!(
                docker_cli(Some(target), &endpoint),
                Some(format!("docker -H tcp://{host}:2376 --tlsverify"))
            );
        }
        assert_eq!(docker_cli(Some("deploy@"), &endpoint), None);
        assert_eq!(docker_cli(Some("db;echo"), &endpoint), None);
    }

    #[test]
    fn docker_host_overrides_only_the_engine_address() {
        let endpoint = DockerEndpoint::from_settings(&json!({"host":"2001:db8::2","port":4243}));
        assert_eq!(
            docker_cli(Some("user@ssh.example.org"), &endpoint).as_deref(),
            Some("docker -H tcp://[2001:db8::2]:4243 --tlsverify")
        );
        for host in ["", "deploy@server", "server:1234", "db;echo", "db other"] {
            let endpoint = DockerEndpoint::from_settings(&json!({"host":host}));
            assert_eq!(docker_cli(Some("ssh.example.org"), &endpoint), None);
        }
    }

    #[test]
    fn each_connection_resolves_its_own_port_and_tls() {
        for (settings, suffix) in [
            (json!({"tls": false}), "2375"),
            (json!({"port": 4243}), "4243 --tlsverify"),
            (json!({"port": 4244, "tls": false}), "4244"),
            (json!({"tls": true}), "2376 --tlsverify"),
        ] {
            let endpoint = DockerEndpoint::from_settings(&settings);
            assert_eq!(
                docker_cli(Some("db"), &endpoint),
                Some(format!("docker -H tcp://db:{suffix}"))
            );
        }
    }

    #[test]
    fn docker_tls_paths_are_quoted_as_single_client_side_arguments() {
        let endpoint = DockerEndpoint::from_settings(&json!({
            "ca_file": "~/test dir/ca.pem",
            "cert_file": "/tmp/O'Brien/cert.pem",
            "key_file": "keys/$(id).pem"
        }));
        assert_eq!(
            docker_cli(Some("db"), &endpoint).as_deref(),
            Some(
                r#"docker -H tcp://db:2376 --tlsverify --tlscacert="$HOME"/'test dir/ca.pem' --tlscert='/tmp/O'"'"'Brien/cert.pem' --tlskey='keys/$(id).pem'"#
            )
        );
        let ca = DockerEndpoint::from_settings(&json!({"ca_file":"ca.pem"}));
        assert_eq!(
            docker_cli(Some("db"), &ca).as_deref(),
            Some("docker -H tcp://db:2376 --tlsverify --tlscacert='ca.pem'")
        );
        assert_eq!(docker_cli(None, &ca).as_deref(), Some("docker"));
    }

    #[test]
    fn docker_arguments_reject_options_redactions_and_shell_syntax() {
        assert!(valid_name("stack-db_1.test"));
        for name in ["", "--help", "db;echo", "db other", "[redacted]", "db$(id)"] {
            assert!(!valid_name(name));
        }
    }
}

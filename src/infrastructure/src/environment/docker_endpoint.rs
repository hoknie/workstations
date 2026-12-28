use serde_json::Value;

pub(crate) struct DockerEndpoint {
    pub host: Option<String>,
    pub port: u16,
    pub tls: bool,
    pub ca_file: Option<String>,
    pub cert_file: Option<String>,
    pub key_file: Option<String>,
}

impl Default for DockerEndpoint {
    fn default() -> Self {
        Self::from_settings(&Value::Null)
    }
}

impl DockerEndpoint {
    pub fn from_settings(settings: &Value) -> Self {
        let tls = settings["tls"].as_bool().unwrap_or(true);
        let port = settings["port"]
            .as_u64()
            .and_then(|port| u16::try_from(port).ok())
            .unwrap_or(if tls { 2376 } else { 2375 });
        Self {
            host: settings["host"].as_str().map(str::to_owned),
            port,
            tls,
            ca_file: settings["ca_file"].as_str().map(str::to_owned),
            cert_file: settings["cert_file"].as_str().map(str::to_owned),
            key_file: settings["key_file"].as_str().map(str::to_owned),
        }
    }
}

use anyhow::{Result, ensure};
use serde_json::Value;
use std::net::IpAddr;

pub struct Server<'a> {
    pub host: &'a str,
    pub port: u16,
    pub authority: String,
    pub tls: bool,
}

fn valid_host(host: &str) -> bool {
    host.parse::<IpAddr>().is_ok()
        || (host.len() <= 253
            && host.split('.').all(|part| {
                (1..=63).contains(&part.len())
                    && !part.starts_with('-')
                    && !part.ends_with('-')
                    && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            }))
}

impl<'a> Server<'a> {
    pub fn parse(doc: &'a Value) -> Result<Option<Self>> {
        let server = &doc["server"];
        if ["host", "port", "public_host", "tls"]
            .iter()
            .all(|k| server[*k].is_null())
        {
            return Ok(None);
        }
        let host = server["host"].as_str().unwrap_or("127.0.0.1");
        let port = u16::try_from(server["port"].as_u64().unwrap_or(7311))?;
        let public = server["public_host"].as_str().unwrap_or(host);
        ensure!(valid_host(host), "invalid server.host");
        ensure!(
            valid_host(public) && !public.parse::<IpAddr>().is_ok_and(|a| a.is_unspecified()),
            "expected a concrete server.public_host for {host}"
        );
        let tls = !server["tls"].is_null();
        ensure!(
            tls || host.parse::<IpAddr>().is_ok_and(|a| a.is_loopback()) || host == "localhost",
            "server.tls.cert and server.tls.key are required for network access"
        );
        let authority = if public.contains(':') {
            format!("[{public}]:{port}")
        } else {
            format!("{public}:{port}")
        };
        Ok(Some(Self {
            host,
            port,
            authority,
            tls,
        }))
    }

    pub fn url(&self) -> String {
        format!(
            "{}://{}/api/v1/snapshot",
            if self.tls { "https" } else { "http" },
            self.authority
        )
    }
}

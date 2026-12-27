use anyhow::{Context, Result, ensure};
#[derive(Clone, Copy)]
pub(super) struct Endpoint<'a> {
    host: &'a str,
    port: &'a str,
}
impl<'a> Endpoint<'a> {
    pub(super) fn parse(endpoint: &'a str) -> Result<Self> {
        let (host, port) = endpoint
            .split_once(':')
            .context("Expected postgres.endpoints.local.url host:port")?;
        ensure!(
            !host.is_empty()
                && host
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
                && port.parse::<u16>().is_ok_and(|n| n > 0),
            "Invalid PostgreSQL host:port"
        );

        Ok(Self { host, port })
    }
    pub(super) fn variables(self, id: &str, password: &str) -> crate::environment::Vars {
        let host = self.host;
        let port = self.port;
        crate::environment::Vars::from([
            ("PGHOST".into(), host.into()),
            ("PGPORT".into(), port.into()),
            ("PGDATABASE".into(), id.into()),
            ("PGUSER".into(), id.into()),
            ("PGPASSWORD".into(), password.to_owned()),
            (
                "DATABASE_URL".into(),
                format!("postgresql://{id}:{password}@{host}:{port}/{id}"),
            ),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::Endpoint;
    #[test]
    fn invalid_endpoints_cannot_be_used_for_postgres_variables() {
        for invalid in [
            "localhost",
            ":5432",
            "host:0",
            "host:65536",
            "host/path:5432",
        ] {
            assert!(Endpoint::parse(invalid).is_err(), "{invalid}");
        }
        let vars = Endpoint::parse("db.local:5432")
            .unwrap()
            .variables("app", "fixture");
        assert_eq!(vars["PGHOST"], "db.local");
        assert_eq!(vars["PGPORT"], "5432");
        assert_eq!(
            vars["DATABASE_URL"],
            "postgresql://app:fixture@db.local:5432/app"
        );
    }
}

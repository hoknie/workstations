use super::super::Runtime;
use crate::progress;
use anyhow::{Result, ensure};
use workspaces::text;

impl Runtime<'_> {
    pub(in crate::runtime) fn verify_login(
        &self,
        db: &str,
        login: &str,
        password: &str,
    ) -> Result<()> {
        // Loopback may use trust authentication in the official PostgreSQL image.
        let service = text(&self.r.placement.control["services"][0]);
        let mut cmd = self.local("docker");
        cmd.args(&self.compose_command()?[1..])
            .args([
                "exec",
                "-T",
                "-e",
                "PGPASSWORD",
                "--",
                service,
                "psql",
                "-X",
                "-w",
                "-h",
                service,
                "-U",
                login,
                "-d",
                db,
                "-c",
                "SELECT 1",
            ])
            .env("PGPASSWORD", password);
        ensure!(
            progress::output(&mut cmd, None, |_| {})?.status.success(),
            "Cannot connect to database {db} as {login}"
        );
        Ok(())
    }

    pub(in crate::runtime) fn psql(
        &self,
        id: &str,
        login: &str,
        password: Option<&str>,
        sql: &str,
    ) -> Result<String> {
        let mut cmd = self.local("docker");
        cmd.args(&self.compose_command()?[1..])
            .args(["exec", "-T", "-e", "WS_DB_NAME", "-e", "WS_DB_USER"])
            .env("WS_DB_USER", login)
            .env("WS_DB_NAME", id);
        if let Some(secret) = password {
            cmd.args(["-e", "WS_DB_PASSWORD"])
                .env("WS_DB_PASSWORD", secret);
        }
        let service = text(&self.r.placement.control["services"][0]);
        let script = r#"exec psql -X -w -qAt -v ON_ERROR_STOP=1 -U "${POSTGRES_USER:-postgres}" -d postgres"#;
        cmd.args(["--", service, "sh", "-c", script]);
        // psql errors can include the expanded CREATE ROLE statement.
        let out = progress::output(&mut cmd, Some(sql.to_owned()), |_| {})?;
        ensure!(out.status.success(), "PostgreSQL setup failed for {id}");
        Ok(String::from_utf8(out.stdout)?)
    }
}

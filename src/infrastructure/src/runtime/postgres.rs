use super::Runtime;
use crate::{environment::Vars, progress};
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::Path,
};
use uuid::Uuid;
use workspaces::{Workspace, strings, text};

const STATE: &str = r"\getenv id WS_DB_NAME
\getenv login WS_DB_USER
SELECT EXISTS(SELECT FROM pg_roles WHERE rolname = :'login'),
       COALESCE((SELECT pg_get_userbyid(datdba) FROM pg_database WHERE datname = :'id'), '');
";
const CREATE: &str = r#"\getenv id WS_DB_NAME
\getenv login WS_DB_USER
\getenv password WS_DB_PASSWORD
SELECT format('CREATE ROLE %I LOGIN PASSWORD %L', :'login', :'password')
  WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname = :'login') \gexec
SELECT format('CREATE DATABASE %I OWNER %I', :'id', :'login')
  WHERE NOT EXISTS (SELECT FROM pg_database WHERE datname = :'id') \gexec
REVOKE CONNECT ON DATABASE :"id" FROM PUBLIC;
"#;

impl Runtime<'_> {
    pub fn provision_postgres(
        &self,
        root: &Path,
        ws: &Workspace,
    ) -> Result<BTreeMap<String, Vars>> {
        let c = &self.r.placement.control;
        ensure!(
            self.r.name == "i:postgres"
                && self.env.ssh.is_none()
                && self.r.permits("exec")
                && c["wait_healthy"] == true
                && strings(&c["services"]).count() == 1,
            "provision_postgres requires a single local i:postgres Compose service with exec and wait_healthy"
        );
        let endpoint = self.expand(text(&self.r.raw["endpoints"]["local"]["url"]))?;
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
        let mut result = BTreeMap::new();
        for service in ws.resources.values() {
            let id = &service.name;
            let control = &service.placement.control;
            if service.kind != "services"
                || service.placement.remote
                || service.placement.readonly
                || control["connection"].is_string()
                || text(&control["workspace"]).starts_with("ssh://")
                || !service.dependencies.iter().any(|d| d.name == self.r.name)
                || strings(&c["provision_postgres"]["exclude"]).any(|s| s == id)
                || strings(&c["provision_postgres"]["from_env"]).any(|s| s == id)
            {
                continue;
            }
            progress::check()?;
            let vars = self
                .database(root, id, host, port)
                .with_context(|| format!("PostgreSQL for {id}"))?;
            result.insert(id.clone(), vars);
        }
        Ok(result)
    }

    fn database(&self, root: &Path, id: &str, host: &str, port: &str) -> Result<Vars> {
        ensure!(
            (1..=63).contains(&id.len())
                && id.as_bytes()[0].is_ascii_alphanumeric()
                && id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
                && !id.starts_with("pg_")
                && !matches!(id, "postgres" | "template0" | "template1"),
            "Invalid or reserved database name: {id}"
        );
        let dir = root.join("var/postgres");
        for path in [root.join("var"), dir.clone()] {
            ensure!(!path.is_symlink(), "Refusing symlink: {}", path.display());
            if !path.try_exists()? {
                fs::DirBuilder::new().mode(0o700).create(path)?;
            }
        }
        let path = dir.join(format!("{id}.env"));
        ensure!(!path.is_symlink(), "Refusing symlink: {}", path.display());
        let state = self.psql(id, id, None, STATE)?;
        let (role, owner) = state
            .trim()
            .split_once('|')
            .context("Cannot inspect database")?;
        ensure!(
            owner.is_empty() || owner == id,
            "Database {id} has a different owner"
        );
        let previous = if path.try_exists()? {
            let meta = path.metadata()?;
            ensure!(
                meta.is_file() && meta.permissions().mode() & 0o077 == 0,
                "Expected a private file: {}",
                path.display()
            );
            Some(fs::read_to_string(&path)?)
        } else {
            None
        };
        let password = if let Some(contents) = &previous {
            contents
                .lines()
                .find_map(|line| line.strip_prefix("PGPASSWORD="))
                .filter(|p| p.len() == 48 && p.bytes().all(|b| b.is_ascii_hexdigit()))
                .context("Invalid PostgreSQL credentials file")?
                .to_owned()
        } else {
            ensure!(
                role == "f",
                "Role {id} already exists. Restore {}",
                path.display()
            );
            format!(
                "{}{}",
                Uuid::new_v4().simple(),
                &Uuid::new_v4().simple().to_string()[..16]
            )
        };
        let vars = Vars::from([
            ("PGHOST".into(), host.into()),
            ("PGPORT".into(), port.into()),
            ("PGDATABASE".into(), id.into()),
            ("PGUSER".into(), id.into()),
            ("PGPASSWORD".into(), password.clone()),
            (
                "DATABASE_URL".into(),
                format!("postgresql://{id}:{password}@{host}:{port}/{id}"),
            ),
        ]);
        // Publish credentials before CREATE ROLE so an interrupted run can resume.
        let contents = vars
            .iter()
            .map(|(k, v)| format!("{k}={v}\n"))
            .collect::<String>();
        if previous.as_deref() != Some(&contents) {
            let tmp = dir.join(format!(".{}.tmp", Uuid::new_v4()));
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&tmp)?;
            if let Err(e) = file
                .write_all(contents.as_bytes())
                .and_then(|_| file.sync_all())
                .and_then(|_| fs::rename(&tmp, &path))
            {
                let _ = fs::remove_file(tmp);
                return Err(e.into());
            }
        }
        if role == "f" || owner.is_empty() {
            self.psql(id, id, Some(&password), CREATE)?;
        }
        Ok(vars)
    }

    /// Existing applications can retain distinct role and database names.
    /// Run only when that application starts, once its own dotenv is resolved.
    pub fn provision_from_env(&self, app: &Runtime<'_>) -> Result<()> {
        let config = &self.r.placement.control["provision_postgres"];
        if !strings(&config["from_env"]).any(|s| s == app.r.name)
            || strings(&config["exclude"]).any(|s| s == app.r.name)
        {
            return Ok(());
        }
        ensure!(
            self.r.permits("exec")
                && self.env.ssh.is_none()
                && app.env.ssh.is_none()
                && app.r.kind == "services",
            "PostgreSQL provisioning requires local controls"
        );
        let path = app.env.cwd.join(
            app.env
                .file
                .as_deref()
                .context("Missing service env.file")?,
        );
        let vars = crate::environment::dotenv(&path)?;
        let get = |key: &str| {
            vars.get(key)
                .filter(|s| !s.is_empty())
                .with_context(|| format!("Missing {key} in {}", path.display()))
        };
        let db = get("POSTGRES_DB")?;
        let login = get("POSTGRES_USER")?;
        let password = get("POSTGRES_PASSWORD")?;
        for name in [db, login] {
            ensure!(
                name.len() <= 63
                    && name.as_bytes()[0].is_ascii_alphanumeric()
                    && name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
                    && !name.starts_with("pg_")
                    && !matches!(name.as_str(), "postgres" | "template0" | "template1"),
                "Reserved or invalid PostgreSQL name"
            );
        }
        let state = self.psql(db, login, None, STATE)?;
        let (exists, owner) = state
            .trim()
            .split_once('|')
            .context("Cannot inspect service database")?;
        ensure!(
            owner.is_empty() || owner == login,
            "Database {db} has a different owner"
        );
        if exists == "t" && owner.is_empty() {
            self.verify_login("postgres", login, password)?;
        }
        if exists == "f" || owner.is_empty() {
            self.psql(db, login, Some(password), CREATE)?;
        }
        self.verify_login(db, login, password)
    }

    fn verify_login(&self, db: &str, login: &str, password: &str) -> Result<()> {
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

    fn psql(&self, id: &str, login: &str, password: Option<&str>, sql: &str) -> Result<String> {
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

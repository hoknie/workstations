use super::{Portal, history, now};
use anyhow::{Context, Result, ensure};
use infrastructure::portal::{private_dir, private_write};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, UNIX_EPOCH},
};
use workspaces::text;

fn location(p: &Portal, id: &str) -> Result<PathBuf> {
    ensure!(portal_domain::valid_id(id), "invalid backup id");
    Ok(p.home.join("backups").join(format!("{id}.wsb")))
}
pub fn list(p: &Portal) -> Result<Vec<Value>> {
    let dir = p.home.join("backups");
    private_dir(&dir)?;
    let mut files = vec![];
    for item in fs::read_dir(dir)? {
        let entry = item?;
        let path = entry.path();
        if path.extension().is_none_or(|s| s != "wsb") || !entry.file_type()?.is_file() {
            continue;
        }
        let meta = entry.metadata()?;
        files.push(json!({"id":path.file_stem().and_then(|s|s.to_str()),"size":meta.len(),"created":meta.modified()?.duration_since(UNIX_EPOCH)?.as_secs()}));
    }
    files.sort_by_key(|f| std::cmp::Reverse(f["created"].as_i64()));
    Ok(files)
}
pub fn read(p: &Portal, id: &str) -> Result<Vec<u8>> {
    Ok(fs::read(location(p, id)?)?)
}

pub async fn create(p: &Portal) -> Result<Value> {
    let _guard = p.edit.lock().await;
    let dir = p.home.join("backups");
    private_dir(&dir)?;
    let id = format!("{}-{}", now(), history::fresh_id());
    let path = location(p, &id)?;
    let mut files = json!({});
    let secrets = p.home.join("secrets");
    if secrets.exists() {
        for item in fs::read_dir(secrets)? {
            let path = item?.path();
            let key = path
                .file_name()
                .and_then(|s| s.to_str())
                .context("invalid secret filename")?;
            uuid::Uuid::parse_str(key)?;
            files[key] = json!(fs::read_to_string(&path)?);
        }
    }
    let oidc = if p.home.join("oidc.json").exists() {
        Some(fs::read_to_string(p.home.join("oidc.json"))?)
    } else {
        None
    };
    let bundle = json!({"format":1,"team":p.team,"records":String::from_utf8(p.db.snapshot().await?)?,"secrets":files,"oidc":oidc});
    let encrypted = p.db.encrypt("bundle-v1", &serde_json::to_vec(&bundle)?)?;
    private_write(&path, encrypted.as_bytes())?;
    let backup = &p.cfg["backups"];
    if let Some(s3) = backup.get("s3") {
        let endpoint = text(&s3["url"]).trim_end_matches('/');
        let region = text(&s3["region"]).to_string();
        let user = p.secret(text(&s3["access_key"]))?;
        let pass = p.secret(text(&s3["secret_key"]))?;
        let remote = format!("{endpoint}/{id}.wsb");
        let src = path.clone();
        tokio::task::spawn_blocking(move || upload(&src, &remote, &region, &user, &pass)).await??;
    }
    for entry in list(p)?
        .into_iter()
        .filter(|e| e["id"] != id)
        .skip(backup["keep"].as_u64().unwrap_or(14).max(1) as usize - 1)
    {
        fs::remove_file(location(p, text(&entry["id"]))?)?;
    }
    Ok(json!({"id":id,"created":now(),"size":encrypted.len()}))
}
fn upload(file: &Path, url: &str, region: &str, user: &str, pass: &str) -> Result<()> {
    ensure!(
        url.starts_with("https://")
            && !user.contains(['\r', '\n', '"', '\\'])
            && !pass.contains(['\r', '\n', '"', '\\']),
        "invalid S3 configuration"
    );
    let mut cmd = Command::new("curl")
        .args([
            "-q",
            "--fail",
            "--silent",
            "--show-error",
            "--max-time",
            "90",
            "--proto",
            "=https",
            "--aws-sigv4",
            &format!("aws:amz:{region}:s3"),
            "--config",
            "-",
            "--upload-file",
        ])
        .arg(file)
        .arg(url)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()?;
    writeln!(
        cmd.stdin.take().context("missing pipe")?,
        "user = \"{user}:{pass}\""
    )?;
    ensure!(cmd.wait()?.success(), "S3 upload failed");
    Ok(())
}
pub async fn restore(p: &Portal, file: &Path) -> Result<()> {
    let data = p.db.decrypt("bundle-v1", &fs::read_to_string(file)?)?;
    let bundle: Value = serde_json::from_slice(&data)?;
    ensure!(
        bundle["format"] == 1 && bundle["team"] == p.team,
        "incompatible backup"
    );
    create(p).await?;
    let dir = p.home.join("secrets");
    private_dir(&dir)?;
    for (key, data) in workspaces::fields(&bundle["secrets"]) {
        uuid::Uuid::parse_str(key)?;
        p.db.decrypt(key, text(data))?;
        private_write(&dir.join(key), text(data).as_bytes())?;
    }
    p.db.restore(text(&bundle["records"]).as_bytes()).await?;
    if let Some(oidc) = bundle["oidc"].as_str() {
        private_write(&p.home.join("oidc.json"), oidc.as_bytes())?;
    } else if p.home.join("oidc.json").try_exists()? {
        fs::remove_file(p.home.join("oidc.json"))?;
    }
    Ok(())
}
pub async fn scheduled(p: Portal) {
    loop {
        let _ = history::prune(&p).await;
        let cfg = &p.cfg["backups"];
        if cfg["enabled"].as_bool().unwrap_or(true)
            && list(&p).is_ok_and(|files| {
                files.first().is_none_or(|f| {
                    now() - f["created"].as_i64().unwrap_or(0)
                        >= cfg["interval"].as_i64().unwrap_or(86400)
                })
            })
            && create(&p).await.is_err()
        {
            eprintln!("{}", json!({"event":"backup_failed","time":now()}));
        }
        tokio::time::sleep(Duration::from_secs(60)).await;
    }
}

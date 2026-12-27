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
    Ok(p.configuration
        .home
        .join("backups")
        .join(format!("{id}.wsb")))
}
pub async fn list(portal: &Portal) -> Result<Vec<Value>> {
    let portal = portal.clone();
    infrastructure::portal::blocking(move || list_files(&portal)).await
}
fn list_files(p: &Portal) -> Result<Vec<Value>> {
    let dir = p.configuration.home.join("backups");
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
pub async fn read(p: &Portal, id: &str) -> Result<axum::body::Body> {
    use tokio::io::AsyncReadExt;
    let file = tokio::fs::File::open(location(p, id)?).await?;
    let chunks = futures_util::stream::try_unfold(file, |mut file| async move {
        let mut bytes = vec![0; 64 * 1024];
        let count = file.read(&mut bytes).await?;
        bytes.truncate(count);
        Ok::<_, std::io::Error>((count != 0).then_some((bytes, file)))
    });
    Ok(axum::body::Body::from_stream(chunks))
}

pub async fn create(p: &Portal) -> Result<Value> {
    let _guard = p.lifecycle.edit.lock().await;
    let records = String::from_utf8(p.db.snapshot().await?)?;
    let portal = p.clone();
    let (id,path,size)=infrastructure::portal::blocking(move ||{
        let p=&portal;
    let dir = p.configuration.home.join("backups");
    private_dir(&dir)?;
    let id = format!("{}-{}", now(), history::fresh_id());
    let path = location(p, &id)?;
    let mut files = json!({});
    let secrets = p.configuration.home.join("secrets");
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
    let oidc = if p.configuration.home.join("oidc.json").exists() {
        Some(fs::read_to_string(p.configuration.home.join("oidc.json"))?)
    } else {
        None
    };
    let bundle = json!({"format":1,"team":p.configuration.team,"records":records,"secrets":files,"oidc":oidc});
    let encrypted = p.db.encrypt("bundle-v1", &serde_json::to_vec(&bundle)?)?;
    private_write(&path, encrypted.as_bytes())?;
    Ok((id,path,encrypted.len()))
    }).await?;
    let backup = &p.configuration.cfg["backups"];
    if let Some(s3) = backup.get("s3") {
        let endpoint = text(&s3["url"]).trim_end_matches('/');
        let region = text(&s3["region"]).to_string();
        let user = p.secret(text(&s3["access_key"])).await?;
        let pass = p.secret(text(&s3["secret_key"])).await?;
        let remote = format!("{endpoint}/{id}.wsb");
        let upload = upload_command(&path, &remote, &region)?;
        tokio::task::spawn_blocking(move || send_backup(upload, &user, &pass)).await??;
    }
    for entry in list(p)
        .await?
        .into_iter()
        .filter(|e| e["id"] != id)
        .skip(backup["keep"].as_u64().unwrap_or(14).max(1) as usize - 1)
    {
        tokio::fs::remove_file(location(p, text(&entry["id"]))?).await?;
    }
    Ok(json!({"id":id,"created":now(),"size":size}))
}
fn upload_command(file: &Path, url: &str, region: &str) -> Result<Command> {
    ensure!(url.starts_with("https://"), "invalid S3 configuration");
    let mut cmd = Command::new("curl");
    cmd.args([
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
    .stdout(Stdio::null());
    Ok(cmd)
}
fn send_backup(mut upload: Command, user: &str, pass: &str) -> Result<()> {
    ensure!(
        !user.contains(['\r', '\n', '"', '\\']) && !pass.contains(['\r', '\n', '"', '\\']),
        "invalid S3 configuration"
    );
    let mut cmd = upload.spawn()?;
    writeln!(
        cmd.stdin.take().context("missing pipe")?,
        "user = \"{user}:{pass}\""
    )?;
    ensure!(cmd.wait()?.success(), "S3 upload failed");
    Ok(())
}
pub async fn restore(p: &Portal, file: &Path) -> Result<()> {
    let portal = p.clone();
    let file = file.to_owned();
    let bundle = infrastructure::portal::blocking(move || {
        let p = &portal;
        let data = p.db.decrypt("bundle-v1", &fs::read_to_string(file)?)?;
        let bundle: Value = serde_json::from_slice(&data)?;
        ensure!(
            bundle["format"] == 1 && bundle["team"] == p.configuration.team,
            "incompatible backup"
        );
        Ok(bundle)
    })
    .await?;
    create(p).await?;
    let portal = p.clone();
    let bundle = infrastructure::portal::blocking(move || {
        let p = &portal;
        let dir = p.configuration.home.join("secrets");
        private_dir(&dir)?;
        for (key, data) in workspaces::fields(&bundle["secrets"]) {
            uuid::Uuid::parse_str(key)?;
            p.db.decrypt(key, text(data))?;
            private_write(&dir.join(key), text(data).as_bytes())?;
        }
        Ok(bundle)
    })
    .await?;
    p.db.restore(text(&bundle["records"]).as_bytes()).await?;
    let portal = p.clone();
    infrastructure::portal::blocking(move || {
        let p = &portal;
        if let Some(oidc) = bundle["oidc"].as_str() {
            private_write(&p.configuration.home.join("oidc.json"), oidc.as_bytes())?;
        } else if p.configuration.home.join("oidc.json").try_exists()? {
            fs::remove_file(p.configuration.home.join("oidc.json"))?;
        }
        Ok(())
    })
    .await
}
pub async fn scheduled(p: Portal) {
    loop {
        let _ = history::prune(&p).await;
        let cfg = &p.configuration.cfg["backups"];
        if cfg["enabled"].as_bool().unwrap_or(true)
            && list(&p).await.is_ok_and(|files| {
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

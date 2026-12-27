use super::super::include_schema::{generated, managed};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    fs,
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Component, Path, PathBuf},
};

pub(in crate::cli) fn read(path: &Path) -> Result<Option<String>> {
    ensure!(!path.is_symlink(), "Refusing symlink: {}", path.display());
    if !path.try_exists()? {
        return Ok(None);
    }
    ensure!(path.is_file(), "Expected file: {}", path.display());
    Ok(Some(
        fs::read_to_string(path).with_context(|| path.display().to_string())?,
    ))
}

pub(in crate::cli) fn write(path: &Path, old: Option<&str>, new: &str) -> Result<()> {
    if Some(new) == old {
        return Ok(());
    }
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir)?;
    ensure!(
        dir.canonicalize()? == dir,
        "Refusing symlink: {}",
        dir.display()
    );
    let tmp = dir.join(format!(".ws-{}.tmp", uuid::Uuid::new_v4()));
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let result = (|| -> Result<()> {
        f.write_all(new.as_bytes())?;
        ensure!(
            read(path)?.as_deref() == old,
            "File changed: {}",
            path.display()
        );
        if old.is_some() {
            f.set_permissions(path.metadata()?.permissions())?;
            fs::rename(&tmp, path)?;
        } else {
            fs::hard_link(&tmp, path)?;
        }
        println!("{}", path.display());
        Ok(())
    })();
    if tmp.exists() {
        let _ = fs::remove_file(tmp);
    }
    result
}

pub(in crate::cli) fn relative(root: &Path, parent: &Path, name: &str) -> Option<PathBuf> {
    let mut path = parent.to_owned();
    for part in Path::new(name).components() {
        match part {
            Component::Normal(p) => path.push(p),
            Component::ParentDir if path != root => {
                path.pop();
            }
            Component::CurDir => {}
            _ => return None,
        }
        if path.is_symlink() {
            return None;
        }
    }
    Some(path)
}
pub(in crate::cli) fn yaml(path: &Path) -> bool {
    path.extension()
        .and_then(|x| x.to_str())
        .is_some_and(|x| x.eq_ignore_ascii_case("yml") || x.eq_ignore_ascii_case("yaml"))
}

fn directive(line: &str) -> Option<&str> {
    let rest = line
        .trim_start_matches('\u{feff}')
        .strip_prefix('#')?
        .trim_start()
        .strip_prefix("yaml-language-server:")?
        .trim_start();
    let path = rest.strip_prefix("$schema=")?.trim();
    path.split('#').next()
}

pub(in crate::cli) fn body<'a>(base: &Value, text: &'a str) -> Option<&'a str> {
    let text = text.trim_start_matches('\u{feff}');
    let line = text.lines().next().unwrap_or_default();
    if let Some(path) = directive(line) {
        let path = Path::new(path);
        let name = path.file_name()?.to_str()?.strip_suffix(".schema.json")?;
        if !matches!(
            path.parent()?.file_name()?.to_str()?,
            ".schemas" | "schemas"
        ) || !managed(base, name)
        {
            return None;
        }
        return Some(text.split_once('\n').map_or("", |(_, s)| s));
    }
    (!text.lines().any(|l| directive(l).is_some())).then_some(text)
}

pub(in crate::cli) fn guard(path: &Path, body: &str, nl: &str) -> String {
    let name = path.file_stem().unwrap().to_string_lossy().to_lowercase();
    if name.contains("docker-compose")
        || matches!(name.as_str(), "compose" | "compose.override")
        || !body.contains("services")
    {
        return body.into();
    }
    let Ok(yaml_serde::Value::Mapping(map)) = yaml_serde::from_str(body) else {
        return body.into();
    };
    if !map
        .get("services")
        .is_some_and(yaml_serde::Value::is_mapping)
        || !map.keys().all(|k| {
            matches!(
                k.as_str(),
                Some(
                    "services"
                        | "version"
                        | "name"
                        | "networks"
                        | "volumes"
                        | "secrets"
                        | "configs"
                )
            )
        })
    {
        return body.into();
    }
    let mut offset = 0;
    for line in body.split_inclusive('\n') {
        let content = line.trim_start();
        if content.is_empty()
            || content.starts_with('#')
            || content.trim() == "---"
            || content.starts_with("--- #")
        {
            offset += line.len();
            continue;
        }
        let column = line.len() - content.len();
        let mut out = body.to_string();
        if let Some(rest) = content
            .strip_prefix("--- ")
            .or(Some(content))
            .and_then(|x| x.trim_start().strip_prefix('{'))
        {
            out.insert_str(offset + line.len() - rest.len(), "<<: {}, ");
        } else if !content.starts_with("---") {
            out.insert_str(offset, &format!("{}<<: {{}}{nl}", &line[..column]));
        }
        return out;
    }
    body.into()
}

pub(in crate::cli) fn prune(root: &Path, base: &Value, active: &BTreeSet<PathBuf>) -> Result<()> {
    let mut candidates = BTreeSet::new();
    for item in fs::read_dir(root.join(".schemas"))? {
        let file = item?.path();
        if !active.contains(&file)
            && !file.is_symlink()
            && file.is_file()
            && file
                .file_name()
                .and_then(|x| x.to_str())
                .and_then(|x| x.strip_suffix(".schema.json"))
                .is_some_and(|n| managed(base, n))
        {
            candidates.insert(file);
        }
    }
    let mut dirs = vec![root.to_owned()];
    while let Some(dir) = dirs.pop() {
        if candidates.is_empty() {
            return Ok(());
        }
        for entry in fs::read_dir(&dir)? {
            let path = entry?.path();
            if path.is_symlink() || path.ends_with(".git") {
                continue;
            }
            if path.is_dir() {
                dirs.push(path);
                continue;
            }
            if !yaml(&path) || !path.is_file() {
                continue;
            }
            for line in fs::read_to_string(&path)?.lines() {
                if let Some(link) = directive(line) {
                    let target = Path::new(link);
                    if target.is_absolute() {
                        candidates.remove(target);
                    } else if let Some(p) = relative(root, &dir, link) {
                        candidates.remove(&p);
                    }
                }
            }
        }
    }
    for path in candidates {
        let name = path
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .trim_end_matches(".schema.json");
        let text = fs::read_to_string(&path)?;
        if generated(base, name, &text) && read(&path)?.as_ref() == Some(&text) {
            fs::remove_file(&path)?;
            println!("{}", path.display());
        }
    }
    Ok(())
}

use anyhow::{Context, Result, ensure};
use std::{fs, io::Write, os::unix::fs::OpenOptionsExt, path::Path};

const URL: &str = concat!(
    "https://raw.githubusercontent.com/hoknie/workstations/v",
    env!("CARGO_PKG_VERSION"),
    "/assets/workspace.schema.json",
);

pub(crate) fn directive() -> String {
    format!("# yaml-language-server: $schema={URL}")
}

fn schema_value<'a>(line: &'a str, header: &mut bool) -> Option<&'a str> {
    // Indented lines after the header may be literal shell commands in YAML.
    let line = if *header { line.trim_start() } else { line };
    *header &= line.is_empty() || line.starts_with('#');
    line.strip_prefix('#')?
        .trim_start()
        .strip_prefix("yaml-language-server:")?
        .trim_start()
        .strip_prefix("$schema")?
        .trim_start()
        .strip_prefix('=')
        .map(str::trim_start)
}

fn mismatched_version(text: &str) -> Option<&str> {
    let mut header = true;
    text.trim_start_matches('\u{feff}')
        .lines()
        .find_map(|line| {
            let url = schema_value(line, &mut header)?.split_whitespace().next()?;
            let tag = url
                .strip_prefix("https://raw.githubusercontent.com/hoknie/workstations/")?
                .strip_suffix("/assets/workspace.schema.json")?;
            let version = tag
                .strip_prefix("refs/tags/")
                .unwrap_or(tag)
                .strip_prefix('v')?;
            let mut parts = version.split('.');
            let valid = (0..3).all(|_| {
                parts
                    .next()
                    .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            }) && parts.next().is_none();
            (valid && version != env!("CARGO_PKG_VERSION")).then_some(version)
        })
}

pub fn editor_schema_mismatch(path: &Path) -> Option<String> {
    // The regular workspace loader reports file errors. This check is advisory.
    mismatched_version(&fs::read_to_string(path).ok()?).map(str::to_owned)
}

fn updated(text: &str, url: &str) -> String {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let bom = &text[..text.len() - body.len()];
    let mut header = true;
    let mut found = false;
    let mut output = String::from(bom);
    for line in body.split_inclusive('\n') {
        let content = line.trim_end_matches(['\r', '\n']);
        if let Some(value) = schema_value(content, &mut header) {
            let start = content.len() - value.len();
            let end = start + value.find(char::is_whitespace).unwrap_or(value.len());
            output.push_str(&line[..start]);
            output.push_str(url);
            output.push_str(&line[end..]);
            found = true;
        } else {
            output.push_str(line);
        }
    }
    if !found {
        let newline = if body
            .split_once('\n')
            .is_some_and(|(first, _)| first.ends_with('\r'))
        {
            "\r\n"
        } else {
            "\n"
        };
        output.insert_str(
            bom.len(),
            &format!("# yaml-language-server: $schema={url}{newline}"),
        );
    }
    output
}

pub fn update_editor_schema(path: &Path) -> Result<bool> {
    set_editor_schema(path, URL)
}

pub fn use_local_editor_schema(path: &Path) -> Result<bool> {
    set_editor_schema(path, "./.schemas/workspace.schema.json")
}

fn set_editor_schema(path: &Path, url: &str) -> Result<bool> {
    let path = path
        .canonicalize()
        .with_context(|| path.display().to_string())?;
    let original = fs::read_to_string(&path)?;
    let replacement = updated(&original, url);
    if replacement == original {
        return Ok(false);
    }

    // Stage beside the resolved file so a failed write cannot truncate the workspace.
    let permissions = fs::metadata(&path)?.permissions();
    ensure!(!permissions.readonly(), "{} is read-only", path.display());
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let result = (|| -> std::io::Result<()> {
        file.write_all(replacement.as_bytes())?;
        file.set_permissions(permissions)?;
        file.sync_all()?;
        fs::rename(&tmp, &path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result.with_context(|| path.display().to_string())?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_schema_points_to_the_bundled_schema() {
        let prefix = format!(
            "https://raw.githubusercontent.com/hoknie/workstations/v{}/",
            env!("CARGO_PKG_VERSION")
        );
        let asset = URL.strip_prefix(&prefix).unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        assert_eq!(
            fs::canonicalize(root.join(asset)).unwrap(),
            fs::canonicalize(root.join("assets/workspace.schema.json")).unwrap()
        );
    }

    #[test]
    fn only_versioned_workspace_directives_report_mismatches() {
        let newer = directive().replace(&format!("/v{}/", env!("CARGO_PKG_VERSION")), "/v999.0.0/");
        assert_eq!(
            mismatched_version(&format!("\u{feff}# note\r\n  {newer}  # editor\r\n")),
            Some("999.0.0")
        );
        for text in [
            directive(),
            "version: 1".into(),
            "# yaml-language-server: $schema=../assets/workspace.schema.json".into(),
            format!("name: |\n  {newer}"),
            newer.replace("hoknie/workstations", "other/project"),
        ] {
            assert_eq!(mismatched_version(&text), None);
        }
    }

    #[test]
    fn preserves_comments_line_endings_and_literal_content() {
        let body = "name: |\r\n  # yaml-language-server: $schema=literal\r\n  hello";
        let original = format!("\u{feff}# heading\r\n{body}");
        let expected = format!("\u{feff}{}\r\n# heading\r\n{body}", directive());
        assert_eq!(updated(&original, URL), expected);
        assert_eq!(updated(&expected, URL), expected);
        let old =
            format!("# heading\r\n  # yaml-language-server: $schema = old.json  # note\r\n{body}");
        assert_eq!(updated(&old, URL), old.replace("old.json", URL));
    }
}

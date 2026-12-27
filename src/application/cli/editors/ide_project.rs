use super::super::include_files::{read, write};
use anyhow::{Result, ensure};
use std::{fs, path::Path};

pub(in crate::cli) fn ignore(root: &Path) -> Result<()> {
    let path = root.join(".gitignore");
    let old = read(&path)?;
    let mut text = old.clone().unwrap_or_default();
    if text.lines().any(|l| {
        matches!(
            l.trim(),
            "/.schemas/" | ".schemas/" | ".schemas" | "/.schemas"
        )
    }) {
        return Ok(());
    }
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    if !text.is_empty() && !text.ends_with('\n') {
        text.push_str(nl);
    }
    text.push_str("/.schemas/");
    text.push_str(nl);
    write(&path, old.as_deref(), &text)
}

const TASK: &str = r#"<configuration id="Shell Script.Workstations schema watch" name="Workstations schema watch" />"#;

fn startup(idea: &Path) -> Result<()> {
    let path = idea.join("startup.xml");
    let old = read(&path)?;
    let mut text = old
        .clone()
        .unwrap_or_else(|| "<project version=\"4\">\n</project>\n".into());
    if text.contains(TASK) {
        return Ok(());
    }
    let component = r#"<component name="ProjectStartupSharedConfiguration""#;
    let bad = || anyhow::anyhow!("Cannot add schema watch to {}", path.display());
    if let Some((_, tail)) = text.split_once(component) {
        let end = tail.find("</component>").ok_or_else(bad)?;
        let pos = tail[..end].find("</configurations>").ok_or_else(bad)?;
        text.insert_str(text.len() - tail.len() + pos, &format!("  {TASK}\n    "));
    } else {
        let end = text.rfind("</project>").ok_or_else(bad)?;
        text.insert_str(end, &format!("  {component}>\n    <configurations>\n      {TASK}\n    </configurations>\n  </component>\n"));
    }
    write(&path, old.as_deref(), &text)
}

fn exclude(text: &str) -> Option<String> {
    for prefix in ["$MODULE_DIR$", "$MODULE_DIR$/..", "$PROJECT_DIR$"] {
        let url = format!("file://{prefix}");
        let opening = format!(r#"<content url="{url}""#);
        let Some((_, tail)) = text.split_once(&opening) else {
            continue;
        };
        let folder = format!(r#"<excludeFolder url="{url}/.schemas" />"#);
        if tail.contains(&format!(r#"url="{url}/.schemas""#)) {
            return Some(text.into());
        }
        let mut out = text.to_string();
        let pos = text.len() - tail.len();
        if tail.trim_start().starts_with("/>") {
            let end = pos + tail.find("/>").unwrap() + 2;
            out.replace_range(pos..end, &format!(">\n      {folder}\n    </content>"));
        } else {
            let end = pos + tail.find("</content>")?;
            out.insert_str(end, &format!("  {folder}\n    "));
        }
        return Some(out);
    }
    None
}

pub(in crate::cli) fn jetbrains(root: &Path) -> Result<()> {
    let idea = root.join(".idea");
    ensure!(!idea.is_symlink(), "Refusing symlink: {}", idea.display());
    startup(&idea)?;
    for item in fs::read_dir(&idea)?.chain(fs::read_dir(root)?) {
        let path = item?.path();
        if path.extension().is_some_and(|ext| ext == "iml")
            && !path.is_symlink()
            && let Some(text) = read(&path)?
            && let Some(new) = exclude(&text)
        {
            return write(&path, Some(&text), &new);
        }
    }
    let modules = idea.join("modules.xml");
    if modules.try_exists()? {
        eprintln!("No root module in .idea. Mark .schemas as Excluded in Project Structure.");
        return Ok(());
    }
    let iml = idea.join("workstations.iml");
    ensure!(
        !iml.try_exists()?,
        "Existing file differs: {}",
        iml.display()
    );
    write(
        &iml,
        None,
        r#"<module type="EMPTY_MODULE" version="4">
  <component name="NewModuleRootManager">
    <content url="file://$MODULE_DIR$">
      <excludeFolder url="file://$MODULE_DIR$/.schemas" />
    </content>
    <orderEntry type="inheritedJdk" />
    <orderEntry type="sourceFolder" forTests="false" />
  </component>
</module>
"#,
    )?;
    write(
        &modules,
        None,
        r#"<project version="4">
  <component name="ProjectModuleManager">
    <modules>
      <module fileurl="file://$PROJECT_DIR$/.idea/workstations.iml" filepath="$PROJECT_DIR$/.idea/workstations.iml" />
    </modules>
  </component>
</project>
"#,
    )
}

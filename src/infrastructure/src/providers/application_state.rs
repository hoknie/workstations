use crate::{environment::Vars, storage::selection::LocalSelection};
use anyhow::{Context, Result};
use serde_json::Value;
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::Path,
};
use workspaces::Diagnostic;
use workspaces::{Workspace, storage::selection::SelectionStore};

pub const EXAMPLE: &str = "<built-in>/config.example.yaml";
#[derive(Clone)]
pub struct ApplicationState {
    pub config: Value,
    pub paths: super::paths::Paths,
    pub vars: Vars,
    pub mode: workspaces::RunMode,
    pub preview: bool,
    pub profile: String,
    pub store: LocalSelection,
}

impl ApplicationState {
    pub fn load(
        path: &Path,
        profile: Option<String>,
        mode: workspaces::RunMode,
        vars: Vars,
    ) -> Result<Self> {
        let (path, config) = if path == Path::new(EXAMPLE) {
            (path.to_owned(), config::example()?)
        } else {
            let absolute = path
                .canonicalize()
                .with_context(|| path.display().to_string())?;
            let data = config::load(&absolute)?;
            (absolute, data)
        };
        let preview = path
            .file_name()
            .is_some_and(|name| name == "config.example.yaml");
        let mut hash = DefaultHasher::new();
        path.hash(&mut hash);
        let state = path
            .parent()
            .unwrap()
            .join(format!("var/ws/{:016x}", hash.finish()));
        let store = if preview {
            LocalSelection::Preview(Default::default())
        } else {
            LocalSelection::File(state.join("selection.json"))
        };
        workspaces::validate(&config)?;
        let profile = match profile {
            Some(p) => p,
            None => store.load()?.profile,
        };
        let profile = if profile.is_empty() {
            workspaces::text(&config["default_profile"]).to_owned()
        } else {
            profile
        };
        Workspace::resolve(&config, &profile, mode)?;
        Ok(Self {
            config,
            paths: super::paths::Paths {
                config: path.clone(),
                root: path.parent().unwrap().into(),
                state,
            },
            vars,
            mode,
            preview,
            profile,
            store,
        })
    }

    pub fn lock(&self) -> Result<Option<fs::File>> {
        if self.preview {
            return Ok(None);
        }
        fs::create_dir_all(&self.paths.state)?;
        let file = fs::File::create(self.paths.state.join("lock"))?;
        file.try_lock().context(Diagnostic::workspace_locked())?;
        Ok(Some(file))
    }
}

use anyhow::{Result, ensure};
use infrastructure::{
    environment::{ContextEnv, Vars},
    providers::application_state::ApplicationState,
    runtime::Runtime,
};
use std::hash::{DefaultHasher, Hash, Hasher};
use workspaces::ControlMethod;
use workspaces::Diagnostic;
use workspaces::Resource;

pub(super) struct Session<'a> {
    pub(super) env: ContextEnv<'a>,
    pub(super) station: &'a ApplicationState,
    pub(super) public: Vars,
}

impl<'a> Session<'a> {
    pub(super) fn runtime(&self, r: &'a Resource) -> Result<Runtime<'a>> {
        let mut hash = DefaultHasher::new();
        r.name.hash(&mut hash);
        let env = self
            .env
            .resolve(r)
            .map_err(|e| Diagnostic::from_error(&e).at(&r.name))?;
        ensure!(
            r.placement.method != ControlMethod::Local || env.ssh.is_none(),
            Diagnostic::ssh_local_unsupported().at(&r.name)
        );
        Ok(Runtime {
            r,
            env,
            state: self
                .station
                .paths
                .state
                .join(format!("{:016x}", hash.finish())),
        })
    }
}

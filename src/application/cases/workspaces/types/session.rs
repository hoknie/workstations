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

pub(in crate::cases::workspaces) struct Session<'a> {
    pub(in crate::cases::workspaces) env: ContextEnv<'a>,
    pub(in crate::cases::workspaces) station: &'a ApplicationState,
    pub(in crate::cases::workspaces) parallelism: Option<std::num::NonZeroUsize>,
    pub(in crate::cases::workspaces) public: Vars,
}

impl<'a> Session<'a> {
    pub(in crate::cases::workspaces) fn runtime(&self, r: &'a Resource) -> Result<Runtime<'a>> {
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

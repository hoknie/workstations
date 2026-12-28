use std::path::PathBuf;

use super::{DockerEndpoint, Vars};

pub struct Environment {
    pub cwd: PathBuf,
    pub child: Vars,
    pub private: std::collections::BTreeSet<String>,
    pub vars: Vars,
    pub(crate) docker: DockerEndpoint,
    pub ssh: Option<(String, u64)>,
    pub file: Option<String>,
}

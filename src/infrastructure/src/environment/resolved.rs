use std::path::PathBuf;

use super::Vars;

pub struct Environment {
    pub cwd: PathBuf,
    pub child: Vars,
    pub private: std::collections::BTreeSet<String>,
    pub vars: Vars,
    pub ssh: Option<(String, u64)>,
    pub file: Option<String>,
}

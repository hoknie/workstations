use std::path::PathBuf;

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub(super) struct ProbeKey {
    pub root: PathBuf,
    pub profile: String,
    pub name: String,
}

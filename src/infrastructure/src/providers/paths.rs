use std::path::PathBuf;

#[derive(Clone)]
pub struct Paths {
    pub config: PathBuf,
    pub root: PathBuf,
    pub state: PathBuf,
}

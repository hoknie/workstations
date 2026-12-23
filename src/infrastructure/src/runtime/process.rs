use crate::environment::Environment;

use std::path::PathBuf;
use workspaces::Resource;

pub struct Runtime<'a> {
    pub r: &'a Resource,
    pub env: Environment,
    pub state: PathBuf,
}

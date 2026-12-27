use anyhow::{Result, ensure};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Foreground,
    Automatic,
    Daemon,
}
impl Mode {
    pub fn resolve(daemon: bool, foreground: bool) -> Result<Self> {
        ensure!(
            !(daemon && foreground),
            "daemon cannot be combined with --foreground"
        );
        Ok(if foreground {
            Self::Foreground
        } else if daemon {
            Self::Daemon
        } else {
            Self::Automatic
        })
    }
}

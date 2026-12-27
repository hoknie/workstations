mod supervisor;
pub use supervisor::Supervisor;
#[cfg(target_os = "macos")]
mod launchd;
#[cfg(not(target_os = "macos"))]
mod systemd;

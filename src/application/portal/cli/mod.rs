mod access;
use commands::action;
use commands::catalog;
mod config;
mod lifecycle;
use arguments::manage;
use arguments::object;
use arguments::options;
use commands::maintenance;
use commands::process;
mod registration;
mod run;
use arguments::audit_format;
pub use audit_format::AuditFormat;
use commands::config_action;
use commands::portal_command;
use commands::portal_reply;
use commands::registry_action;
use commands::shortcuts;
pub use config_action::ConfigAction;
pub(crate) use options::Options;
pub use portal_command::PortalCommand;
pub use portal_reply::PortalReply;
pub(crate) use registration::from_dashboard;
pub use registry_action::RegistryAction;
pub(crate) use run::run;

use arguments::metadata;

mod commands;

mod arguments;

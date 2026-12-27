mod admin;
pub(crate) use crate::lifecycle::background;
pub(crate) use crate::lifecycle::browser;
use commands::binding_command;
use commands::command;
use editors::auto_complete;
use parameters::admin_args;
use parameters::arguments;
#[cfg(test)]
mod command_tests;
pub(crate) use crate::lifecycle::daemon;
use commands::config_command;
use commands::dashboard;
#[cfg(test)]
mod documentation;
use editors::ide_assets;
use editors::ide_project;
use editors::include_files;
use editors::include_schema;
use editors::include_sync;
use editors::include_watch;
mod initialize;
pub(crate) use crate::lifecycle::mode;
mod output;
pub(crate) use crate::lifecycle::process;
use commands::profile_command;
use parameters::render_format;
mod run;
mod selections;
mod serve;
use commands::server_command;
use commands::token_command;
use parameters::status_format;
use parameters::variable;
use parameters::workspace_options;
pub use run::run;

mod commands;

mod parameters;

mod editors;

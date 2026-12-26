mod agent;
pub(super) mod agent_link;
mod cancellation;
mod channel;
mod client;
mod commands;
mod connections;
mod directory;
mod dispatch;
pub(super) mod enrollment;
#[cfg(test)]
mod enrollment_tests;
mod local;
pub(super) mod managed;
#[cfg(test)]
mod managed_tests;
mod projection;
mod remote;
mod routes;
mod target;
#[cfg(test)]
mod tests;

pub(crate) use agent::join;
pub(crate) use dispatch::{cancel, execute, preflight};
pub(crate) use routes::routes;
mod ticket_kind;
pub use ticket_kind::TicketKind;

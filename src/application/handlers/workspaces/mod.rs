mod dispatch;
mod http;
pub(super) use dispatch::{dispatch, read, watch_status};
pub(crate) use http::{execute, resource, snapshot};

mod projection;

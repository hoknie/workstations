mod dispatch;
mod http;
pub(super) use dispatch::{dispatch, read};
pub(crate) use http::{execute, resource, snapshot};

mod projection;

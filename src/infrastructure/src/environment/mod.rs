mod context;
mod resolved;
mod variables;
pub use context::ContextEnv;
pub use resolved::Environment;
pub use variables::{Vars, expand, initialize};

pub(crate) use variables::dotenv;

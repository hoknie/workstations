use workspaces::transfers::selection::Binding;

pub(crate) enum Access<'a> {
    Local(Option<Binding>),
    Watch {
        partial: &'a dyn Fn(serde_json::Value),
        permitted: Option<&'a std::collections::BTreeSet<String>>,
    },
    Peer(&'a str),
    Portal(
        Option<Binding>,
        &'a std::collections::BTreeSet<String>,
        Option<std::num::NonZeroUsize>,
    ),
}

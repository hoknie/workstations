use crate::portal::scheduling::batch::Selection;
pub(in crate::portal) enum Mode {
    Validate,
    Stream(tokio::sync::mpsc::Sender<anyhow::Result<serde_json::Value>>),
    Execute(Option<Selection>),
}

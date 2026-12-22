use crate::dto::selection::Selection;
use anyhow::Result;

pub trait SelectionStore {
    fn load(&self) -> Result<Selection>;
    fn save(&mut self, selection: Selection) -> Result<()>;
}

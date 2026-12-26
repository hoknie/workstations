#[derive(Debug, Default, PartialEq, Eq)]
pub struct Decision {
    pub allowed_by: Vec<String>,
    pub denied_by: Vec<String>,
}

impl Decision {
    pub fn allowed(&self) -> bool {
        !self.allowed_by.is_empty() && self.denied_by.is_empty()
    }
}

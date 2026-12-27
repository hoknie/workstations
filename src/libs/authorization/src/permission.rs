use crate::Action;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Permission {
    Builtin(Action),
    Named(String),
}
impl Permission {
    pub fn parse(id: &str) -> Option<Self> {
        if let Ok(action) = id.parse() {
            return Some(Self::Builtin(action));
        }
        id.strip_prefix("action:")
            .filter(|name| !name.is_empty())
            .map(|_| Self::Named(id.to_owned()))
    }
    pub fn covers(&self, action: &str) -> bool {
        match self {
            Self::Builtin(permission) => permission.covers(action),
            Self::Named(name) => name == action,
        }
    }
}
impl AsRef<str> for Permission {
    fn as_ref(&self) -> &str {
        match self {
            Self::Builtin(action) => action.as_ref(),
            Self::Named(name) => name,
        }
    }
}

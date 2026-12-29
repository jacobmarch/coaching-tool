use serde::{Deserialize, Serialize};

/// Opaque identifier for a strategy. Generated once, never reused, never derived from content.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StrategyId(String);

impl StrategyId {
    pub fn generate() -> Self {
        Self(format!("str_{}", uuid::Uuid::new_v4().simple()))
    }

    /// Accepts only IDs produced by [`StrategyId::generate`]; anything else is rejected.
    pub fn parse(raw: &str) -> Option<Self> {
        let hex = raw.strip_prefix("str_")?;
        (hex.len() == 32
            && hex
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()))
        .then(|| Self(raw.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Opaque ID with a fixed prefix, e.g. `ply_` for players. Random, never derived from content.
pub fn new_opaque_id(prefix: &str) -> String {
    format!("{prefix}_{}", uuid::Uuid::new_v4().simple())
}

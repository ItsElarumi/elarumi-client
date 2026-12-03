//! Shared Elarumi Client domain types and business rules.
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Edition { Java, Bedrock }
impl std::fmt::Display for Edition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self { Self::Java => write!(f, "Java"), Self::Bedrock => write!(f, "Bedrock") }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstanceProfile {
    pub id: Uuid, pub name: String, pub edition: Edition,
    pub game_version: Option<String>, pub loader: Option<String>, pub created_at: DateTime<Utc>,
}
impl InstanceProfile {
    pub fn new(name: impl Into<String>, edition: Edition) -> Result<Self, CoreError> {
        let name = name.into().trim().to_owned();
        if name.is_empty() { return Err(CoreError::EmptyName); }
        if name.chars().count() > 64 { return Err(CoreError::NameTooLong); }
        Ok(Self { id: Uuid::new_v4(), name, edition, game_version: None, loader: None, created_at: Utc::now() })
    }
}
#[derive(Debug, Error, PartialEq, Eq)]
pub enum CoreError {
    #[error("Instance name cannot be empty")] EmptyName,
    #[error("Instance name cannot exceed 64 characters")] NameTooLong,
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn creates_named_profile() { let p=InstanceProfile::new("Survival",Edition::Java).unwrap(); assert_eq!(p.name,"Survival"); }
    #[test] fn rejects_blank_profile_name() { assert_eq!(InstanceProfile::new("  ",Edition::Java).unwrap_err(),CoreError::EmptyName); }
}

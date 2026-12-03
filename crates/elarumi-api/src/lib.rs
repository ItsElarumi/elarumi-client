//! Typed boundary for optional Elarumi-hosted services. No network calls in foundation build.
use serde::{Deserialize, Serialize};
use thiserror::Error;
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceConfig { pub base_url: String, pub enabled: bool }
#[derive(Debug, Error)]
pub enum ApiError {
    #[error("Elarumi online services are not configured")] NotConfigured,
    #[error("The requested service operation is not implemented yet")] NotImplemented,
}
pub trait ElarumiService { fn service_name(&self) -> &'static str; }

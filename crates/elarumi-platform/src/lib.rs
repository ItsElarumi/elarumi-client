//! Edition-specific capabilities. Concrete integrations are added in later milestones.
use elarumi_core::Edition;
use thiserror::Error;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capability { DiscoverLocalInstall, ManageProfiles, InstallCommunityContent, LaunchGame, ServerAdministration }
#[derive(Debug, Error)]
pub enum PlatformError { #[error("Capability is not implemented for {0}")] NotImplemented(Edition) }
pub fn supports(edition: Edition, capability: Capability) -> bool {
    match (edition, capability) {
        (_, Capability::ManageProfiles | Capability::DiscoverLocalInstall) => true,
        (Edition::Java, Capability::InstallCommunityContent) => true,
        (Edition::Bedrock, Capability::InstallCommunityContent) => false,
        (_, Capability::LaunchGame | Capability::ServerAdministration) => false,
    }
}

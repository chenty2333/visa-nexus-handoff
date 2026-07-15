mod bundle;
mod contract;
mod nexus_native;
mod registry;
mod trace;

pub use bundle::{PublicationMode, publish_bundle, verify_bundle};
pub use contract::{
    ACCEPTED_REFINEMENT_MAP_SHA256, ACCEPTED_WIRE_CONTRACT_SHA256, RefinementMap,
    VISA_CONCRETE_REGISTRY_SHA256, WireContract, load_refinement_map, load_wire_contract,
    parse_refinement_map, parse_wire_contract,
};
pub use nexus_native::*;
pub use registry::{ACCEPTED_REGISTRY_SHA256, CaseDefinition, FaultRegistry, load_registry};
pub use trace::{
    CaseTrace, MutationReport, execute_all_cases, execute_case, run_mutation_suite,
    verify_case_trace,
};

use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConformanceError {
    detail: String,
}

impl ConformanceError {
    pub(crate) fn new(detail: impl Into<String>) -> Self {
        Self { detail: detail.into() }
    }
}

impl fmt::Display for ConformanceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.detail)
    }
}

impl std::error::Error for ConformanceError {}

impl From<std::io::Error> for ConformanceError {
    fn from(value: std::io::Error) -> Self {
        Self::new(value.to_string())
    }
}

impl From<serde_json::Error> for ConformanceError {
    fn from(value: serde_json::Error) -> Self {
        Self::new(value.to_string())
    }
}

impl From<toml::de::Error> for ConformanceError {
    fn from(value: toml::de::Error) -> Self {
        Self::new(value.to_string())
    }
}

impl From<joint_model::ModelError> for ConformanceError {
    fn from(value: joint_model::ModelError) -> Self {
        Self::new(value.to_string())
    }
}

pub(crate) type Result<T> = std::result::Result<T, ConformanceError>;

pub(crate) fn sha256(bytes: &[u8]) -> String {
    use sha2::{Digest as _, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}

pub(crate) fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value.bytes().all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

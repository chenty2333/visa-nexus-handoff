use std::collections::BTreeSet;

use joint_model::Event;
use serde::{Deserialize, Serialize};

use crate::{ConformanceError, Result, sha256};

pub const REGISTRY_SCHEMA: &str = "visa-nexus-handoff.fault-matrix.v1";
pub const CLAIM_ID: &str = "bounded-joint-handoff-refinement-v1";
pub const EXPECTED_CASE_COUNT: usize = 15;
pub const ACCEPTED_REGISTRY_SHA256: &str =
    "4cd85c9aea5178d62f281179157cbded70ce9377e65bcffc667fa7929f281436";

const REGISTRY_TEXT: &str = include_str!("../../../specs/joint-handoff/fault-matrix.toml");

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FaultRegistry {
    pub schema: String,
    pub claim_id: String,
    pub expected_count: usize,
    pub normative: bool,
    pub description: String,
    #[serde(rename = "case")]
    pub cases: Vec<CaseDefinition>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaseDefinition {
    pub id: String,
    pub title: String,
    pub terminal: String,
    pub events: Vec<String>,
    pub expected: Vec<String>,
    pub assertions: Vec<String>,
    pub forbidden: Vec<String>,
}

pub fn load_registry() -> Result<FaultRegistry> {
    let observed_sha256 = sha256(REGISTRY_TEXT.as_bytes());
    if observed_sha256 != ACCEPTED_REGISTRY_SHA256 {
        return Err(ConformanceError::new(format!(
            "fault registry digest drifted: expected {ACCEPTED_REGISTRY_SHA256}, observed {observed_sha256}"
        )));
    }
    let registry: FaultRegistry = toml::from_str(REGISTRY_TEXT)?;
    validate_registry(&registry)?;
    Ok(registry)
}

pub fn registry_bytes() -> &'static [u8] {
    REGISTRY_TEXT.as_bytes()
}

fn validate_registry(registry: &FaultRegistry) -> Result<()> {
    if registry.schema != REGISTRY_SCHEMA
        || registry.claim_id != CLAIM_ID
        || registry.expected_count != EXPECTED_CASE_COUNT
        || registry.cases.len() != EXPECTED_CASE_COUNT
        || !registry.normative
    {
        return Err(ConformanceError::new(
            "fault registry header differs from the accepted contract",
        ));
    }
    let mut ids = BTreeSet::new();
    for definition in &registry.cases {
        if definition.id.is_empty() || !ids.insert(definition.id.as_str()) {
            return Err(ConformanceError::new(format!(
                "duplicate or empty fault case id: {:?}",
                definition.id
            )));
        }
        if definition.events.len() != definition.expected.len() || definition.events.is_empty() {
            return Err(ConformanceError::new(format!(
                "{} has mismatched or empty event/outcome vectors",
                definition.id
            )));
        }
        if !matches!(definition.terminal.as_str(), "destination-active" | "source-thawed") {
            return Err(ConformanceError::new(format!(
                "{} has unsupported terminal {}",
                definition.id, definition.terminal
            )));
        }
        let mut assertions = BTreeSet::new();
        for assertion in &definition.assertions {
            if !assertions.insert(assertion) {
                return Err(ConformanceError::new(format!(
                    "{} repeats assertion {assertion}",
                    definition.id
                )));
            }
        }
        for (event, expected) in definition.events.iter().zip(&definition.expected) {
            Event::parse(event).map_err(|_| {
                ConformanceError::new(format!("{} contains unknown event {event}", definition.id))
            })?;
            if expected != "applied"
                && expected != "idempotent"
                && !expected.starts_with("rejected:")
            {
                return Err(ConformanceError::new(format!(
                    "{} contains invalid expected outcome {expected}",
                    definition.id
                )));
            }
        }
    }
    Ok(())
}

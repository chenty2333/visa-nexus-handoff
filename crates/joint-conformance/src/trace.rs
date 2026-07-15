use joint_model::{
    ApplyResult, Decision, DestinationAuthority, Event, JointState, Owner, Phase, SourceAuthority,
};
use serde::{Deserialize, Serialize};

use crate::{ACCEPTED_REGISTRY_SHA256, CaseDefinition, ConformanceError, FaultRegistry, Result};

pub const TRACE_SCHEMA: &str = "visa-nexus-handoff.case-trace.v1";
pub const MUTATION_SCHEMA: &str = "visa-nexus-handoff.mutation-report.v1";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaseTrace {
    pub schema: String,
    pub case_id: String,
    pub registry_sha256: String,
    pub steps: Vec<TraceStep>,
    pub assertions: Vec<String>,
    pub final_state: JointState,
    pub final_state_sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TraceStep {
    pub index: usize,
    pub event: String,
    pub outcome: String,
    pub before_state_sha256: String,
    pub after_state_sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MutationReport {
    pub schema: String,
    pub registry_sha256: String,
    pub mutations: Vec<MutationResult>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MutationResult {
    pub id: String,
    pub rejected: bool,
}

pub fn execute_all_cases(registry: &FaultRegistry) -> Result<Vec<CaseTrace>> {
    registry.cases.iter().map(execute_case).collect()
}

pub fn execute_case(definition: &CaseDefinition) -> Result<CaseTrace> {
    let mut state = JointState::default();
    let mut steps = Vec::with_capacity(definition.events.len());
    for (index, (event_id, expected)) in
        definition.events.iter().zip(&definition.expected).enumerate()
    {
        let event = Event::parse(event_id)?;
        let before_state_sha256 = state.digest()?;
        let outcome = state.apply(event)?;
        let after_state_sha256 = state.digest()?;
        let label = outcome.label();
        if &label != expected {
            return Err(ConformanceError::new(format!(
                "{} step {index} {} returned {label}, expected {expected}",
                definition.id, event_id
            )));
        }
        if matches!(outcome, ApplyResult::Rejected(_)) && before_state_sha256 != after_state_sha256
        {
            return Err(ConformanceError::new(format!(
                "{} step {index} mutated state on rejection",
                definition.id
            )));
        }
        steps.push(TraceStep {
            index,
            event: event.id().to_owned(),
            outcome: label,
            before_state_sha256,
            after_state_sha256,
        });
    }
    check_terminal(definition, &state)?;
    evaluate_assertions(definition, &state, &steps)?;
    let final_state_sha256 = state.digest()?;
    Ok(CaseTrace {
        schema: TRACE_SCHEMA.to_owned(),
        case_id: definition.id.clone(),
        registry_sha256: ACCEPTED_REGISTRY_SHA256.to_owned(),
        steps,
        assertions: definition.assertions.clone(),
        final_state: state,
        final_state_sha256,
    })
}

pub fn verify_case_trace(definition: &CaseDefinition, trace: &CaseTrace) -> Result<()> {
    if trace.schema != TRACE_SCHEMA
        || trace.case_id != definition.id
        || trace.registry_sha256 != ACCEPTED_REGISTRY_SHA256
        || trace.assertions != definition.assertions
        || trace.steps.len() != definition.events.len()
    {
        return Err(ConformanceError::new(format!(
            "{} trace header or population differs from the registry",
            definition.id
        )));
    }

    let mut state = JointState::default();
    for (index, ((event_id, expected), recorded)) in
        definition.events.iter().zip(&definition.expected).zip(&trace.steps).enumerate()
    {
        if recorded.index != index || recorded.event != *event_id || recorded.outcome != *expected {
            return Err(ConformanceError::new(format!(
                "{} trace step {index} differs from the fixed schedule",
                definition.id
            )));
        }
        let before = state.digest()?;
        if recorded.before_state_sha256 != before {
            return Err(ConformanceError::new(format!(
                "{} trace step {index} has a false before-state digest",
                definition.id
            )));
        }
        let outcome = state.apply(Event::parse(event_id)?)?;
        let after = state.digest()?;
        if outcome.label() != *expected || recorded.after_state_sha256 != after {
            return Err(ConformanceError::new(format!(
                "{} trace step {index} does not replay",
                definition.id
            )));
        }
        if matches!(outcome, ApplyResult::Rejected(_)) && before != after {
            return Err(ConformanceError::new(format!(
                "{} trace step {index} violates rejection failure atomicity",
                definition.id
            )));
        }
    }
    if trace.final_state != state || trace.final_state_sha256 != state.digest()? {
        return Err(ConformanceError::new(format!(
            "{} final state is not the replayed state",
            definition.id
        )));
    }
    check_terminal(definition, &state)?;
    evaluate_assertions(definition, &state, &trace.steps)
}

fn check_terminal(definition: &CaseDefinition, state: &JointState) -> Result<()> {
    let matches = match definition.terminal.as_str() {
        "destination-active" => state.phase == Phase::DestinationActive,
        "source-thawed" => state.phase == Phase::SourceThawed,
        _ => false,
    };
    if !matches {
        return Err(ConformanceError::new(format!(
            "{} ended in {:?}, expected {}",
            definition.id, state.phase, definition.terminal
        )));
    }
    Ok(())
}

fn evaluate_assertions(
    definition: &CaseDefinition,
    state: &JointState,
    steps: &[TraceStep],
) -> Result<()> {
    for assertion in &definition.assertions {
        let passed = match assertion.as_str() {
            "all-invariants" => state.check_invariants().is_ok(),
            "destination-active" => {
                state.phase == Phase::DestinationActive
                    && state.destination_authority == DestinationAuthority::Active
            }
            "destination-inactive" => state.destination_authority != DestinationAuthority::Active,
            "source-active" => state.source_authority == SourceAuthority::Active,
            "source-closed" => state.source_authority == SourceAuthority::Closed,
            "decision-abort" => state.decision == Decision::Abort,
            "decision-commit" => state.decision == Decision::Commit,
            "gate-open" => !state.freeze_gate_closed,
            "gate-closed" => state.freeze_gate_closed,
            "cohort-exact" => {
                state.registered_effects == state.frozen_registered_effects
                    && state.committed_effects == state.frozen_committed_effects
            }
            "committed-effects-quiesced" => {
                state.committed_effects == state.quiesced_committed_effects
            }
            "registered-effect-retry-completed" => {
                state.registered_effects == 1
                    && state.frozen_registered_effects == 1
                    && state.frozen_committed_effects == 0
                    && state.committed_effects == 1
            }
            "binding-advanced" => state.binding_epoch > 1,
            "blocker-retained" => state.unresolved_tombstones > 0,
            "owner-destination-a" => state.owner == Owner::DestinationA,
            "single-destination" => state.selected_destination == Some(joint_model::Destination::A),
            "has-idempotent" => steps.iter().any(|step| step.outcome == "idempotent"),
            "all-rejections-failure-atomic" => steps.iter().all(|step| {
                !step.outcome.starts_with("rejected:")
                    || step.before_state_sha256 == step.after_state_sha256
            }),
            value if value.starts_with("has-rejection:") => {
                let expected = &value["has-rejection:".len()..];
                steps.iter().any(|step| step.outcome == format!("rejected:{expected}"))
            }
            _ => false,
        };
        if !passed {
            return Err(ConformanceError::new(format!(
                "{} failed assertion {assertion}",
                definition.id
            )));
        }
    }
    Ok(())
}

pub fn run_mutation_suite(registry: &FaultRegistry) -> Result<MutationReport> {
    let base = execute_case(&registry.cases[0])?;
    let unknown_abort_base = execute_case(&registry.cases[2])?;
    let terminal_abort_base = execute_case(&registry.cases[7])?;
    let mutations = vec![
        mutate("registry-digest", &base, |trace| trace.registry_sha256 = "0".repeat(64)),
        mutate("case-id", &base, |trace| trace.case_id.push_str("-tampered")),
        mutate("event-substitution", &base, |trace| {
            trace.steps[1].event = "activate-destination-a".to_owned();
        }),
        mutate("outcome-forgery", &base, |trace| trace.steps[2].outcome = "applied".to_owned()),
        mutate("before-digest", &base, |trace| {
            trace.steps[0].before_state_sha256 = "0".repeat(64);
        }),
        mutate("after-digest", &base, |trace| {
            trace.steps[0].after_state_sha256 = "0".repeat(64);
        }),
        mutate("step-omission", &base, |trace| {
            trace.steps.remove(0);
        }),
        mutate("final-state", &base, |trace| {
            trace.final_state.source_authority = SourceAuthority::Active;
        }),
        mutate("unknown-thaw", &unknown_abort_base, |trace| {
            trace.steps[6].outcome = "applied".to_owned();
        }),
        mutate("equivocal-terminal-receipt", &terminal_abort_base, |trace| {
            trace.steps.push(TraceStep {
                index: trace.steps.len(),
                event: "decide-commit".to_owned(),
                outcome: "applied".to_owned(),
                before_state_sha256: trace.final_state_sha256.clone(),
                after_state_sha256: trace.final_state_sha256.clone(),
            });
        }),
    ]
    .into_iter()
    .map(|(id, trace)| {
        let definition = if id == "unknown-thaw" {
            &registry.cases[2]
        } else if id == "equivocal-terminal-receipt" {
            &registry.cases[7]
        } else {
            &registry.cases[0]
        };
        MutationResult {
            id: id.to_owned(),
            rejected: verify_case_trace(definition, &trace).is_err(),
        }
    })
    .collect::<Vec<_>>();
    let admitted = mutations
        .iter()
        .filter(|mutation| !mutation.rejected)
        .map(|mutation| mutation.id.as_str())
        .collect::<Vec<_>>();
    if !admitted.is_empty() {
        return Err(ConformanceError::new(format!(
            "mutation suite admitted corrupted traces: {admitted:?}"
        )));
    }
    Ok(MutationReport {
        schema: MUTATION_SCHEMA.to_owned(),
        registry_sha256: ACCEPTED_REGISTRY_SHA256.to_owned(),
        mutations,
    })
}

fn mutate(
    id: &'static str,
    base: &CaseTrace,
    mutation: impl FnOnce(&mut CaseTrace),
) -> (&'static str, CaseTrace) {
    let mut trace = base.clone();
    mutation(&mut trace);
    (id, trace)
}

pub(crate) fn verify_mutation_report(
    registry: &FaultRegistry,
    report: &MutationReport,
) -> Result<()> {
    let expected = run_mutation_suite(registry)?;
    if report != &expected {
        return Err(ConformanceError::new("mutation report differs from an independent rerun"));
    }
    Ok(())
}

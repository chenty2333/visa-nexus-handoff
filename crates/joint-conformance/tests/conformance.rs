use joint_conformance::{
    ACCEPTED_REGISTRY_SHA256, execute_all_cases, load_registry, run_mutation_suite,
    verify_case_trace,
};

#[test]
fn fixed_registry_executes_and_replays_all_fifteen_cases() {
    let registry = load_registry().unwrap();
    assert_eq!(registry.cases.len(), 15);
    let traces = execute_all_cases(&registry).unwrap();
    for (definition, trace) in registry.cases.iter().zip(&traces) {
        assert_eq!(trace.registry_sha256, ACCEPTED_REGISTRY_SHA256);
        verify_case_trace(definition, trace).unwrap();
    }
}

#[test]
fn retained_mutation_corpus_is_rejected() {
    let registry = load_registry().unwrap();
    let report = run_mutation_suite(&registry).unwrap();
    assert_eq!(report.mutations.len(), 10);
    assert!(report.mutations.iter().all(|mutation| mutation.rejected));
}

#[test]
fn trace_parser_rejects_unknown_fields() {
    let registry = load_registry().unwrap();
    let trace = joint_conformance::execute_case(&registry.cases[0]).unwrap();
    let mut value = serde_json::to_value(trace).unwrap();
    value.as_object_mut().unwrap().insert("verified".to_owned(), serde_json::Value::Bool(true));
    assert!(serde_json::from_value::<joint_conformance::CaseTrace>(value).is_err());
}

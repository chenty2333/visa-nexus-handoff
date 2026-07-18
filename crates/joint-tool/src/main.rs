use std::{env, path::PathBuf, process::ExitCode};

use joint_conformance::{
    ACCEPTED_NEXUS_EFFECT_PEER_NATIVE_V1_FREEZE_SHA256,
    ACCEPTED_NEXUS_EFFECT_PEER_NATIVE_V1_REFINEMENT_V2_SHA256, PublicationMode,
    load_nexus_effect_peer_native_v1_freeze, load_nexus_effect_peer_native_v1_refinement_v2,
    load_registry, publish_bundle, verify_bundle,
};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("joint-tool: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let arguments = env::args().skip(1).collect::<Vec<_>>();
    match arguments.as_slice() {
        [command] if command == "registry" => {
            let registry = load_registry()?;
            println!(
                "registry={} cases={} claim={}",
                joint_conformance::ACCEPTED_REGISTRY_SHA256,
                registry.cases.len(),
                registry.claim_id
            );
            Ok(())
        }
        [command] if command == "nexus-effect-peer-v1-mapping-v2" => {
            let mapping = load_nexus_effect_peer_native_v1_refinement_v2()?;
            let freeze = load_nexus_effect_peer_native_v1_freeze()?;
            println!(
                "mapping={} freeze={} operations={} receipts={} status={}",
                ACCEPTED_NEXUS_EFFECT_PEER_NATIVE_V1_REFINEMENT_V2_SHA256,
                ACCEPTED_NEXUS_EFFECT_PEER_NATIVE_V1_FREEZE_SHA256,
                freeze.operations.len(),
                freeze.receipt_kinds.len(),
                mapping.status
            );
            Ok(())
        }
        [command, artifact_root, formal_root] if command == "run" => {
            let repository_root = repository_root();
            publish_bundle(
                &repository_root,
                &PathBuf::from(artifact_root),
                &PathBuf::from(formal_root),
            )?;
            println!("joint handoff evidence bundle: {artifact_root}");
            Ok(())
        }
        [command, artifact_root] if command == "verify" => {
            verify_bundle(&PathBuf::from(artifact_root), PublicationMode::Published)?;
            println!("joint handoff evidence verification: PASS {artifact_root}");
            Ok(())
        }
        _ => Err(concat!(
            "usage: joint-tool <registry|nexus-effect-peer-v1-mapping-v2|",
            "run ARTIFACT_ROOT FORMAL_LOG_ROOT|verify ARTIFACT_ROOT>"
        )
        .into()),
    }
}

fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|path| path.parent())
        .expect("joint-tool must remain under crates/joint-tool")
        .to_path_buf()
}

use std::{env, path::PathBuf, process::ExitCode};

use joint_conformance::{
    ACCEPTED_NEXUS_EFFECT_PEER_NATIVE_V1_FREEZE_SHA256,
    ACCEPTED_NEXUS_EFFECT_PEER_NATIVE_V1_REFINEMENT_V2_SHA256, PublicationMode, load_registry,
    load_verified_nexus_effect_peer_mapping_v2, publish_bundle, verify_bundle,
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
            let verified = load_verified_nexus_effect_peer_mapping_v2()?;
            let mapping = verified.contract();
            let freeze = verified.freeze();
            println!(
                concat!(
                    "mapping={} freeze={} operations={} receipts={} ",
                    "codec=source-derived transcript=local-fixture ",
                    "snapshot=pin-only upstream-process=not-executed status={}"
                ),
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

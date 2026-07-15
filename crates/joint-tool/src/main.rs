use std::{env, path::PathBuf, process::ExitCode};

use joint_conformance::{PublicationMode, load_registry, publish_bundle, verify_bundle};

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
        _ => Err(
            "usage: joint-tool <registry|run ARTIFACT_ROOT FORMAL_LOG_ROOT|verify ARTIFACT_ROOT>"
                .into(),
        ),
    }
}

fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|path| path.parent())
        .expect("joint-tool must remain under crates/joint-tool")
        .to_path_buf()
}

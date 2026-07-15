use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use joint_conformance::{PublicationMode, publish_bundle, verify_bundle};

static NEXT_TEMP: AtomicU64 = AtomicU64::new(1);

#[test]
fn bundle_is_relocatable_and_fail_closed_under_structural_mutations() {
    let temporary = temp_root();
    let formal = temporary.join("formal-input");
    let bundle = temporary.join("bundle");
    let relocated = temporary.join("relocated");
    fs::create_dir_all(&formal).unwrap();
    write_formal_logs(&formal);

    publish_bundle(&repository_root(), &bundle, &formal).unwrap();
    verify_bundle(&bundle, PublicationMode::Published).unwrap();
    fs::rename(&bundle, &relocated).unwrap();
    verify_bundle(&relocated, PublicationMode::Published).unwrap();

    let upstreams = relocated.join("inputs/upstreams.lock.toml");
    let original = fs::read(&upstreams).unwrap();
    fs::write(&upstreams, b"tampered\n").unwrap();
    assert!(verify_bundle(&relocated, PublicationMode::Published).is_err());
    fs::write(&upstreams, &original).unwrap();

    for contract in [
        "inputs/joint-handoff-wire-v1.md",
        "inputs/wire-v1.toml",
        "inputs/refinement-map.toml",
        "inputs/nexus-native-v1-refinement.toml",
        "inputs/nexus-native-v1-refinement.md",
    ] {
        let path = relocated.join(contract);
        let original = fs::read(&path).unwrap();
        fs::write(&path, b"replacement contract input\n").unwrap();
        assert!(
            verify_bundle(&relocated, PublicationMode::Published).is_err(),
            "replacement must fail closed for {contract}"
        );
        fs::write(&path, &original).unwrap();

        fs::remove_file(&path).unwrap();
        assert!(
            verify_bundle(&relocated, PublicationMode::Published).is_err(),
            "missing input must fail closed for {contract}"
        );
        fs::write(&path, &original).unwrap();
    }

    fs::write(relocated.join("unmanifested"), b"extra").unwrap();
    assert!(verify_bundle(&relocated, PublicationMode::Published).is_err());
    fs::remove_file(relocated.join("unmanifested")).unwrap();

    fs::write(relocated.join("bundle-incomplete"), b"late marker\n").unwrap();
    assert!(verify_bundle(&relocated, PublicationMode::Published).is_err());
    fs::remove_file(relocated.join("bundle-incomplete")).unwrap();

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("inputs", relocated.join("unexpected-link")).unwrap();
        assert!(verify_bundle(&relocated, PublicationMode::Published).is_err());
        fs::remove_file(relocated.join("unexpected-link")).unwrap();
    }

    verify_bundle(&relocated, PublicationMode::Published).unwrap();
    fs::remove_dir_all(temporary).unwrap();
}

fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().and_then(Path::parent).unwrap().to_path_buf()
}

fn temp_root() -> PathBuf {
    let nonce = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir()
        .join(format!("visa-nexus-handoff-bundle-test-{}-{nonce}", std::process::id()));
    if root.exists() {
        fs::remove_dir_all(&root).unwrap();
    }
    fs::create_dir_all(&root).unwrap();
    root
}

fn write_formal_logs(root: &Path) {
    let version = "TLC2 Version 2026.07.09.134028 (rev: 227f61b)\n";
    for name in ["safety", "progress"] {
        fs::write(
            root.join(format!("{name}.log")),
            format!(
                "{version}Model checking completed. No error has been found.\nFORMAL_RESULT PASS {name}\n"
            ),
        )
        .unwrap();
    }
    fs::write(
        root.join("rollback-counterexample.log"),
        format!(
            "{version}Error: Invariant NoForkedAuthorityHistory is violated.\nFORMAL_RESULT PASS rollback-counterexample\n"
        ),
    )
    .unwrap();
}

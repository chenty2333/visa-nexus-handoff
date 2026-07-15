#!/bin/sh
set -eu

repo_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
artifact_root=

while [ "$#" -gt 0 ]; do
    case "$1" in
        --artifact-root)
            test "$#" -ge 2 || {
                echo '--artifact-root requires a path' >&2
                exit 2
            }
            artifact_root=$2
            shift 2
            ;;
        *)
            echo "unknown gate argument: $1" >&2
            exit 2
            ;;
    esac
done

cd "$repo_root"
mkdir -p target
formal_root=$(mktemp -d "$repo_root/target/joint-formal-XXXXXX")
if [ -z "$artifact_root" ]; then
    artifact_root=$(mktemp -d "$repo_root/target/joint-evidence-XXXXXX")
else
    case "$artifact_root" in
        /*) ;;
        *) artifact_root=$repo_root/$artifact_root ;;
    esac
    if [ -e "$artifact_root" ]; then
        test -d "$artifact_root" && test -z "$(find "$artifact_root" -mindepth 1 -maxdepth 1 -print -quit)" || {
            echo "artifact root must be absent or empty: $artifact_root" >&2
            exit 2
        }
    else
        mkdir -p "$artifact_root"
    fi
fi
relocated=$artifact_root.relocated
test ! -e "$relocated" || {
    echo "relocation target already exists: $relocated" >&2
    exit 2
}

cleanup() {
    rm -rf "$formal_root"
    if [ -e "$relocated" ] && [ ! -e "$artifact_root" ]; then
        mv "$relocated" "$artifact_root"
    fi
}
trap cleanup EXIT HUP INT TERM

cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-features
cargo run --locked -p joint-tool -- registry

TLC_WORKERS=${TLC_WORKERS:-auto} \
    specs/joint-handoff/check.sh "$formal_root"
cargo run --locked -p joint-tool -- run "$artifact_root" "$formal_root"
cargo run --locked -p joint-tool -- verify "$artifact_root"
mv "$artifact_root" "$relocated"
cargo run --locked -p joint-tool -- verify "$relocated"
mv "$relocated" "$artifact_root"
cargo run --locked -p joint-tool -- verify "$artifact_root"

printf 'JOINT_STAGE0_RESULT PASS artifact_root=%s registry=%s\n' \
    "$artifact_root" \
    4cd85c9aea5178d62f281179157cbded70ce9377e65bcffc667fa7929f281436

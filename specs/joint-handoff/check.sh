#!/bin/sh
set -eu

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repo_root=$(CDPATH= cd -- "$script_dir/../.." && pwd)
jar=${TLA2TOOLS_JAR:-$repo_root/third_party/tlaplus/1.8.0-227f61b/tla2tools-227f61b.jar}
expected_sha=33de7da9ce1b7fffb9d1c184021178dbb051747be48504e65c584c423721a32e
expected_version='TLC2 Version 2026.07.09.134028 (rev: 227f61b)'
workers=${TLC_WORKERS:-auto}
output=${1:-$repo_root/target/joint-formal}

case "$output" in
    /*) ;;
    *) output=$repo_root/$output ;;
esac

for command_name in cat cut grep java mkdir rm sed sha256sum; do
    command -v "$command_name" >/dev/null 2>&1 || {
        echo "missing formal-check command: $command_name" >&2
        exit 2
    }
done

test -f "$jar" || {
    echo "missing pinned TLA+ tools JAR: $jar" >&2
    exit 2
}
observed_sha=$(sha256sum "$jar" | cut -d' ' -f1)
test "$observed_sha" = "$expected_sha" || {
    echo "TLA+ tools digest mismatch: expected $expected_sha, observed $observed_sha" >&2
    exit 1
}
version_output=$(java -cp "$jar" tlc2.TLC -version 2>&1 || true)
version_line=$(printf '%s\n' "$version_output" | sed -n '/./{p;q;}')
test "$version_line" = "$expected_version" || {
    echo "TLC version mismatch: expected '$expected_version', observed '$version_line'" >&2
    exit 1
}

mkdir -p "$output"
for name in safety.log progress.log rollback-counterexample.log; do
    test ! -e "$output/$name" || {
        echo "refusing to replace formal log: $output/$name" >&2
        exit 2
    }
done

cleanup() {
    rm -rf "$script_dir/states"
    rm -f "$script_dir"/*_TTrace_*.bin "$script_dir"/*_TTrace_*.tla
}
trap cleanup EXIT HUP INT TERM

run_success() {
    name=$1
    config=$2
    log=$output/$name.log
    cleanup
    if ! java -XX:+UseParallelGC -cp "$jar" tlc2.TLC \
        -cleanup \
        -workers "$workers" \
        -config "$script_dir/$config" \
        "$script_dir/JointHandoff.tla" >"$log" 2>&1; then
        cat "$log" >&2
        echo "formal model failed: $name" >&2
        exit 1
    fi
    grep -F "$expected_version" "$log" >/dev/null
    grep -F 'Model checking completed. No error has been found.' "$log" >/dev/null
    printf 'FORMAL_RESULT PASS %s\n' "$name" >>"$log"
    printf 'formal result: PASS %s\n' "$name"
}

run_rollback_counterexample() {
    name=rollback-counterexample
    log=$output/$name.log
    cleanup
    if java -XX:+UseParallelGC -cp "$jar" tlc2.TLC \
        -cleanup \
        -workers "$workers" \
        -config "$script_dir/JointHandoffRollbackCounterexampleMC.cfg" \
        "$script_dir/JointHandoff.tla" >"$log" 2>&1; then
        cat "$log" >&2
        echo "rollback counterexample was not found" >&2
        exit 1
    fi
    grep -F "$expected_version" "$log" >/dev/null
    grep -F 'Invariant NoForkedAuthorityHistory is violated' "$log" >/dev/null
    printf 'FORMAL_RESULT PASS %s\n' "$name" >>"$log"
    printf 'formal result: PASS %s\n' "$name"
}

run_success safety JointHandoffSafetyMC.cfg
run_success progress JointHandoffProgressMC.cfg
run_rollback_counterexample

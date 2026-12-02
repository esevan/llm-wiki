"""Drive exactly one normal native suite and two isolated burst tests."""
import json
import os
from pathlib import Path
import re
import subprocess


PREFIX = "native::task_execution_runtime::tests::"
PARENT = PREFIX + "turn_start_burst_preserves_identity_formal_request_and_completion"
CHILD = PREFIX + "child_thread_burst_does_not_poison_parent_turn_routing"


def test_binary(build_log):
    matches = set()
    with build_log.open() as source:
        for line in source:
            artifact = json.loads(line)
            if (
                artifact.get("reason") == "compiler-artifact"
                and artifact["target"]["name"] == "llm_wiki_desktop"
                and artifact["profile"]["test"]
                and artifact.get("executable")
            ):
                matches.add(artifact["executable"])
    if len(matches) != 1:
        raise SystemExit(f"Expected exactly one test binary; got {len(matches)}")
    return matches.pop()


def main():
    root = Path(os.environ["RUNNER_TEMP"])
    output = root / "native-burst"
    binary = test_binary(root / "native-burst-build.jsonl")
    results = {}
    for name, extra, expected in (
        ("suite", [], (("Parent", PARENT), ("Child", CHILD))),
        ("parent", ["--exact", PARENT], (("Parent", PARENT),)),
        ("child", ["--exact", CHILD], (("Child", CHILD),)),
    ):
        log = output / f"{name}.libtest.log"
        env = os.environ.copy()
        env.pop("RUST_TEST_THREADS", None)
        env["LLM_WIKI_BURST_DIAGNOSTIC_LOG"] = str(output / name)
        result = None
        with log.open("w") as destination:
            try:
                result = subprocess.run(
                    [binary, *extra],
                    cwd="src-tauri",
                    env=env,
                    stdout=destination,
                    stderr=subprocess.STDOUT,
                    check=False,
                    timeout=600,
                ).returncode
            except subprocess.TimeoutExpired:
                print(f"{name}: outer watchdog expired")
        # Ensure an exact selector typo or omitted probe never appears as green.
        body = log.read_text(errors="replace")
        statuses = {}
        for fixture, full_name in expected:
            found = re.findall(
                rf"^test {re.escape(full_name)} \.\.\. (ok|FAILED)$", body, re.M
            )
            trace = output / f"{name}.{fixture}.log"
            statuses[fixture] = {
                "libtest_status": found[0] if len(found) == 1 else None,
                "trace_present": trace.is_file(),
            }
            if trace.is_file():
                print(f"{name}: {trace.read_text().rstrip()}")
        results[name] = {"exit": result, "fixtures": statuses}
    (output / "result.json").write_text(json.dumps(results, indent=2) + "\n")
    print(json.dumps(results, indent=2))
    return any(
        result["exit"] != 0
        or any(
            status["libtest_status"] != "ok" or not status["trace_present"]
            for status in result["fixtures"].values()
        )
        for result in results.values()
    )


if __name__ == "__main__":
    raise SystemExit(main())

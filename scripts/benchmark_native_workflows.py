#!/usr/bin/env python3
"""Read-only, opt-in local synthetic native workflow runner with per-call metrics.

The bridge only accepts the caller's exact model and /v1/chat/completions.
Credentials are supplied in BENCH_PROVIDER_KEY, never logged or written.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import urllib.error
import urllib.parse
import urllib.request


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--provider", required=True)
    parser.add_argument("--model", required=True)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--profiles", default="default,fast")
    parser.add_argument("--cases")
    parser.add_argument("--test-name", default="live_complex_workflow_benchmark", choices=["live_complex_workflow_benchmark", "live_feature_note_report_benchmark", "live_complex_additional_feature_benchmark"])
    parser.add_argument("--timeout", type=int, default=180)
    args = parser.parse_args()
    target = urllib.parse.urlsplit(args.provider)
    if target.scheme != "http" or target.hostname != "127.0.0.1" or not target.port or target.path.rstrip("/") != "/v1" or target.username or target.password or target.query or target.fragment:
        parser.error("provider must be an explicit HTTP loopback /v1 endpoint")
    if not args.binary.is_file():
        parser.error("compiled opt-in test binary required")
    args.output.parent.mkdir(parents=True, exist_ok=True)
    trace_path = args.output.with_suffix(".http.jsonl")
    # A provider call must finish before another begins. Avoid artificially
    # improving latency by changing server concurrency during evaluation.
    lock = threading.Lock()
    secret = os.environ.get("BENCH_PROVIDER_KEY", "")
    target_url = args.provider.rstrip("/") + "/chat/completions"
    agent_prompts = {}
    root = Path(__file__).resolve().parent.parent
    for path in (root / "agents").glob("*/prompt.md"):
        text = path.read_text().strip()
        if text:
            agent_prompts[text] = path.parent.name

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *unused):
            pass

        def do_POST(self):
            if self.path != "/v1/chat/completions":
                self.send_error(404)
                return
            try:
                n = int(self.headers["Content-Length"])
                if n > 16 * 1024 * 1024:
                    self.send_error(413)
                    return
                data = self.rfile.read(n)
                request = json.loads(data)
                if request.get("model") != args.model or request.get("stream") is True:
                    self.send_error(400)
                    return
            except (ValueError, TypeError, KeyError):
                self.send_error(400)
                return
            with lock:
                start_ms = time.time_ns() // 1_000_000
                clock = time.monotonic()
                style = request.get("response_format") or {}
                schema = (style.get("json_schema") or {}).get("name")
                system = (request.get("messages") or [{}])[0].get("content", "")
                if not isinstance(system, str):
                    system = ""
                stage = schema or agent_prompts.get(system.strip())
                if not stage:
                    # Unified contracts embed the full agent prompt in an operation
                    # template. Identify only unique matches, not guesses.
                    matching = [name for prompt, name in agent_prompts.items() if prompt in system]
                    if len(matching) == 1:
                        stage = matching[0]
                headers = {"Content-Type": "application/json"}
                if secret:
                    headers["Authorization"] = "Bearer " + secret
                http_status = 599
                response_body = b'{"error":{"message":"local benchmark request failed"}}'
                try:
                    req = urllib.request.Request(target_url, data=data, headers=headers, method="POST")
                    with urllib.request.urlopen(req, timeout=max(args.timeout, 120) + 10) as r:
                        http_status = r.status
                        response_body = r.read()
                except urllib.error.HTTPError as e:
                    http_status = e.code
                    response_body = e.read()
                except (TimeoutError, OSError):
                    pass
                try:
                    reply = json.loads(response_body)
                except ValueError:
                    reply = {}
                row = {
                    "modelRequested": args.model,
                    "modelReturned": reply.get("model"),
                    "stage": stage,
                    "systemHash": hashlib.sha256(system.encode()).hexdigest(),
                    "httpStatus": http_status,
                    "startedEpochMs": start_ms,
                    "endedEpochMs": time.time_ns() // 1_000_000,
                    "elapsedMs": round((time.monotonic() - clock) * 1000),
                    "requestBytes": len(data),
                    "responseBytes": len(response_body),
                    "usage": reply.get("usage"),
                }
                with trace_path.open("a", encoding="utf-8") as f:
                    f.write(json.dumps(row, ensure_ascii=False) + "\n")
                try:
                    self.send_response(http_status)
                    self.send_header("Content-Type", "application/json")
                    self.send_header("Content-Length", str(len(response_body)))
                    self.end_headers()
                    self.wfile.write(response_body)
                except (BrokenPipeError, ConnectionResetError):
                    pass

    if args.output.exists() or trace_path.exists():
        parser.error("output exists; choose a fresh path to preserve benchmark evidence")
    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    # Wait for the final request before releasing the provider slot.
    server.daemon_threads = False
    thread = threading.Thread(target=server.serve_forever)
    thread.start()
    env = os.environ.copy()
    env.update({
        "BENCH_PROVIDER_URL": f"http://127.0.0.1:{server.server_port}/v1",
        "BENCH_PROVIDER_MODEL": args.model,
        "BENCH_PROVIDER_KEY": "local-bridge",
        "BENCH_WORKFLOW_TIMEOUT": str(args.timeout),
        "BENCH_WORKFLOW_PROFILES": args.profiles,
    })
    if args.cases:
        env["BENCH_WORKFLOW_CASES"] = args.cases
        env["BENCH_FEATURE_CASES"] = args.cases
    try:
        with args.output.open("x", encoding="utf-8") as f:
            result = subprocess.run([str(args.binary.resolve()), args.test_name, "--ignored", "--nocapture", "--test-threads=1"], cwd=root / "src-tauri", env=env, stdout=f, stderr=subprocess.STDOUT, check=False)
        return result.returncode
    finally:
        server.shutdown()
        server.server_close()
        thread.join()


if __name__ == "__main__":
    raise SystemExit(main())

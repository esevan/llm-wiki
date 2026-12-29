#!/usr/bin/env python3
"""Read-only, opt-in local synthetic native workflow runner with per-call metrics.

The bridge only accepts the caller's exact model and /v1/chat/completions.
Credentials are supplied in BENCH_PROVIDER_KEY, never logged or written.
"""
import argparse
import base64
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


def transport_error_kind(exc):
    """Only classify typed timeout exceptions as timeout; never record exception text."""
    if isinstance(exc, TimeoutError):
        return "timeout"
    if isinstance(exc, urllib.error.URLError) and isinstance(exc.reason, TimeoutError):
        return "timeout"
    return "transport_error"


def sha256_file(path):
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(block)
    return h.hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--provider", required=True)
    parser.add_argument("--model", required=True)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--profiles", default="default,fast")
    parser.add_argument("--cases")
    parser.add_argument("--test-name", default="live_complex_workflow_benchmark", choices=["live_complex_workflow_benchmark", "live_feature_note_report_benchmark", "live_complex_additional_feature_benchmark", "live_feature_workflow_v2_benchmark"])
    parser.add_argument("--timeout", type=int, default=180)
    parser.add_argument("--capture-io", action="store_true", help="Record exact synthetic benchmark request and model content; never use with personal or production inputs")
    args = parser.parse_args()
    target = urllib.parse.urlsplit(args.provider)
    if target.scheme != "http" or target.hostname != "127.0.0.1" or not target.port or target.path.rstrip("/") != "/v1" or target.username or target.password or target.query or target.fragment:
        parser.error("provider must be an explicit HTTP loopback /v1 endpoint")
    if not args.binary.is_file():
        parser.error("compiled opt-in test binary required")
    args.output.parent.mkdir(parents=True, exist_ok=True)
    trace_path = args.output.with_suffix(".http.jsonl")
    io_path = args.output.with_suffix(".io.jsonl")
    # A provider call must finish before another begins. Avoid artificially
    # improving latency by changing server concurrency during evaluation.
    lock = threading.Lock()
    secret = os.environ.get("BENCH_PROVIDER_KEY", "")
    target_url = args.provider.rstrip("/") + "/chat/completions"
    agent_prompts = {}
    call_index = 0
    root = Path(__file__).resolve().parent.parent
    harness_commit = subprocess.run(["git", "-C", str(root), "rev-parse", "HEAD"], text=True, capture_output=True, check=False)
    harness_ref = harness_commit.stdout.strip() if harness_commit.returncode == 0 else None
    harness_hash = sha256_file(Path(__file__).resolve())
    runtime_ref = os.environ.get("BENCH_SOURCE_REF")
    binary_hash = sha256_file(args.binary.resolve())
    provider_timeout_seconds = max(args.timeout, 120) + 10
    for path in (root / "agents").glob("*/*.md"):
        if path.name not in ("prompt.md", "AGENT.md"):
            continue
        text = path.read_text().strip()
        if text.startswith("---\n"):
            parts = text.split("---\n", 2)
            if len(parts) == 3:
                text = parts[2].strip()
        if text:
            agent_prompts[text] = path.parent.name

    def synthetic_io(value):
        """Preserve context exactly except credentials and embedded image bytes."""
        if isinstance(value, dict):
            return {key: synthetic_io(item) for key, item in value.items()
                    if key.lower().replace("-", "_") not in
                    {"authorization", "api_key", "apikey", "access_token", "refresh_token", "password"}}
        if isinstance(value, list):
            return [synthetic_io(item) for item in value]
        if isinstance(value, str):
            if value.startswith("data:image/") and ";base64," in value:
                header, payload = value.split(",", 1)
                try:
                    raw = base64.b64decode(payload, validate=True)
                    digest = hashlib.sha256(raw).hexdigest()
                    return {"syntheticImageSha256": digest, "bytes": len(raw),
                            "mediaType": header.removeprefix("data:").removesuffix(";base64")}
                except (ValueError, TypeError):
                    return {"syntheticImageSha256": hashlib.sha256(value.encode()).hexdigest(),
                            "encoding": "invalid-data-url"}
            if secret and secret in value:
                return value.replace(secret, "[REDACTED]")
        return value

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *unused):
            pass

        def do_POST(self):
            nonlocal call_index
            accepted_ms = time.time_ns() // 1_000_000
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
                call_index += 1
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
                transport_kind = None
                response_body = b'{"error":{"message":"local benchmark request failed"}}'
                try:
                    req = urllib.request.Request(target_url, data=data, headers=headers, method="POST")
                    with urllib.request.urlopen(req, timeout=provider_timeout_seconds) as r:
                        http_status = r.status
                        response_body = r.read()
                except urllib.error.HTTPError as e:
                    http_status = e.code
                    response_body = e.read()
                except (TimeoutError, OSError) as exc:
                    transport_kind = transport_error_kind(exc)
                try:
                    reply = json.loads(response_body)
                except ValueError:
                    reply = {}
                row = {
                    "callIndex": call_index,
                    "acceptedEpochMs": accepted_ms,
                    "providerQueueMs": max(0, start_ms - accepted_ms),
                    "modelRequested": args.model,
                    "modelReturned": reply.get("model"),
                    "stage": stage,
                    "systemHash": hashlib.sha256(system.encode()).hexdigest(),
                    "httpStatus": http_status,
                    "transportErrorKind": transport_kind,
                    "timeoutSeconds": provider_timeout_seconds,
                    "nativeTimeoutSeconds": args.timeout,
                    "harnessRef": harness_ref,
                    "harnessFileSha256": harness_hash,
                    "runtimeSourceRef": runtime_ref,
                    "binarySha256": binary_hash,
                    "startedEpochMs": start_ms,
                    "endedEpochMs": time.time_ns() // 1_000_000,
                    "elapsedMs": round((time.monotonic() - clock) * 1000),
                    "requestBytes": len(data),
                    "responseBytes": len(response_body),
                    "usage": reply.get("usage"),
                }
                with trace_path.open("a", encoding="utf-8") as f:
                    f.write(json.dumps(row, ensure_ascii=False) + "\n")
                if args.capture_io:
                    # Never log provider headers or error bodies; successful model
                    # content and exact benchmark request fields are sufficient.
                    # Keep only public model response content and finish metadata; never retain
                    # private reasoning fields or tool traces in benchmark evidence.
                    choices = None
                    if 200 <= http_status < 300 and isinstance(reply.get("choices"), list):
                        choices = []
                        for choice in reply["choices"]:
                            msg = choice.get("message") or {}
                            choices.append({**{k: choice[k] for k in ("index", "finish_reason", "native_finish_reason") if k in choice}, "message": {k: msg[k] for k in ("role", "content") if k in msg}})
                    io_row = {**row, "request": synthetic_io(request),
                              "responseChoices": synthetic_io(choices)}
                    with io_path.open("a", encoding="utf-8") as f:
                        f.write(json.dumps(io_row, ensure_ascii=False) + "\n")
                try:
                    self.send_response(http_status)
                    self.send_header("Content-Type", "application/json")
                    self.send_header("Content-Length", str(len(response_body)))
                    self.end_headers()
                    self.wfile.write(response_body)
                except (BrokenPipeError, ConnectionResetError):
                    pass

    if args.output.exists() or trace_path.exists() or (args.capture_io and io_path.exists()):
        parser.error("output exists; choose a fresh path to preserve benchmark evidence")
    if args.capture_io:
        fd = os.open(io_path, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600)
        os.close(fd)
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

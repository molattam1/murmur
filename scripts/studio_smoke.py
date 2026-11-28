#!/usr/bin/env python3
"""Check the packaged CLI and HTTP server together. Python standard library only."""
import base64
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
import http.client
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import threading
from tempfile import TemporaryDirectory

BINARY = Path(sys.argv[1] if len(sys.argv) > 1 else "target/release/murmur").resolve()


@contextmanager
def provider_fixture():
    ready = threading.Barrier(5, timeout=10)  # Four provider calls and the test.
    release = threading.Event()
    profile = {
        "title": "Travel cup", "audience": "Commuters", "benefit": "Hot coffee",
        "alternative": "Paper cup", "relative_value": 0.6, "friction": 0.3,
        "assumptions": ["Commuters can refill the cup."],
    }

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_POST(self):
            if self.path != "/v1/chat/completions":
                self.send_error(404)
                return
            if self.headers.get("Authorization") != "Bearer smoke-test-key":
                self.send_error(401)
                return
            body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            brief = body["messages"][-1]["content"]
            ready.wait()
            if not release.wait(12):
                self.send_error(504)
                return
            if brief == "Unavailable":
                self.send_error(503)
                return
            content = "incomplete profile" if brief == "Malformed" else json.dumps(profile)
            encoded = json.dumps({"choices": [{"message": {"content": content}}]}).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(encoded)))
            self.end_headers()
            self.wfile.write(encoded)

    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as mock:
        listener = threading.Thread(target=mock.serve_forever, kwargs={"poll_interval": 0.05})
        listener.start()
        try:
            yield mock.server_port, ready, release
        finally:
            release.set()
            ready.abort()
            mock.shutdown()
            listener.join()


def check_study_capacity(request, ready, release):
    def study(brief, ai=True):
        payload = {"brief": brief, "mode": "static", "seed": 42, "ai": ai}
        status, body, _ = request(
            "POST", "/api/studies", json.dumps(payload), {"Content-Type": "application/json"}
        )
        return status, json.loads(body)

    with ThreadPoolExecutor(max_workers=4) as pool:
        for briefs in [
            ["Cup", "Mug", "Unavailable", "Malformed"],
            ["First recovered", "Second recovered", "Third recovered", "Fourth recovered"],
        ]:
            release.clear()
            pending = [pool.submit(study, brief) for brief in briefs]
            try:
                ready.wait()  # Every worker has reached the upstream provider.
                status, body = study("Extra study", ai=False)
                assert status == 429 and "error" in body, (status, body)
                status, body, _ = request("GET", "/api/status")
                assert status == 200 and json.loads(body)["model"] == "smoke-fixture"
            finally:
                release.set()
            for brief, task in zip(briefs, pending):
                status, result = task.result()
                if brief in ("Unavailable", "Malformed"):
                    assert status == 502 and result.get("error"), (brief, status, result)
                else:
                    assert status == 200 and result["source"]["model"] == "smoke-fixture"


def check_field_study(request, env):
    status, raw, _ = request("GET", "/api/field/example")
    assert status == 200
    brief = json.loads(raw)
    headers = {"Content-Type": "application/json"}
    status, body, _ = request("POST", "/api/field/design", raw, headers)
    assert status == 200
    spec = json.loads(body)
    assert len(spec["tasks"]) == 4
    status, html, metadata = request("POST", "/api/field/ballot", body, headers)
    assert status == 200 and metadata["Content-Disposition"].startswith("attachment")
    public = json.loads(re.search(rb'<script type="application/json" id="study">(.*?)</script>', html, re.S)[1])
    for task in public["tasks"]:
        assert set(card["id"] for card in task["options"]) == {"offer_a", "offer_b", "none"}
        assert all("features" not in card for card in task["options"])
    # Generated fixtures exercise integration only. They are not research participants.
    responses = [{
        "schema_version": 1, "design_id": public["design_id"], "participant_id": f"fixture-{i}",
        "choices": {task["id"]: task["options"][(i + j) % 3]["id"] for j, task in enumerate(spec["tasks"])},
    } for i in range(15)]
    payload = {"design": spec, "responses": responses}
    status, analyzed, _ = request("POST", "/api/field/analyze", json.dumps(payload), headers)
    report = json.loads(analyzed)
    assert status == 200 and report["participant_count"] == 15 and report["status"] == "evaluated"
    assert report["validation"]["test_participants"] == 3
    assert len(report["price_effects"]) == 2
    for effect in report["price_effects"]:
        assert effect["comparisons_per_price"] == 30
        assert effect["low_count"] == effect["high_count"] == 10
        assert effect["change_pp"] == 0
    with TemporaryDirectory() as directory:
        root = Path(directory)
        offers, design, ballot = (root / filename for filename in ("brief.json", "design.json", "ballot.html"))
        offers.write_text(json.dumps(brief))
        def run(*args):
            return subprocess.check_output([str(BINARY), "field", *map(str, args)], env=env, stderr=subprocess.PIPE)
        run("design", offers, "--out", design)
        assert json.loads(design.read_bytes()) == spec
        run("ballot", design, "--out", ballot)
        assert ballot.read_bytes() == html
        files = root / "returns"
        files.mkdir()
        for i, response in enumerate(responses):
            (files / f"{i}.json").write_text(json.dumps(response))
        assert json.loads(run("analyze", design, files)) == report
    payload["responses"] = responses[:1] * 2
    assert request("POST", "/api/field/analyze", json.dumps(payload), headers)[0] == 422
    brief["offers"][0]["low"] = brief["offers"][0]["high"] + 1e-12
    assert request("POST", "/api/field/design", json.dumps(brief), headers)[0] == 422


def check_studio(mock_port, ready, release):
    env = {key: os.environ[key] for key in ("PATH", "SystemRoot", "TEMP", "TMPDIR") if key in os.environ}
    env.update(
        MURMUR_API_BASE=f"http://127.0.0.1:{mock_port}/v1",
        MURMUR_API_KEY="smoke-test-key", MURMUR_MODEL="smoke-fixture",
    )
    with subprocess.Popen(
        [str(BINARY), "serve", "--port", "0"], stderr=subprocess.PIPE, text=True, env=env
    ) as server:
        try:
            line = server.stderr.readline()
            port = int(re.search(r"127\.0\.0\.1:(\d+)", line)[1])

            def request(method, path, body=None, headers=None):
                connection = http.client.HTTPConnection("127.0.0.1", port, timeout=15)
                try:
                    connection.request(method, path, body, headers or {})
                    response = connection.getresponse()
                    return response.status, response.read(), response.headers
                finally:
                    connection.close()

            for asset in ["/", "/app.js", "/app.css", "/field", "/field.css", "/field.js", "/fonts/dm-sans.woff2", "/fonts/instrument-serif.woff2"]:
                status, body, headers = request("GET", asset)
                assert status == 200 and len(body) > 100, asset
                assert headers["Content-Security-Policy"] and headers["X-Content-Type-Options"]
            assert request("GET", "/missing")[0] == 404
            assert request("GET", "/api/status", headers={"Host": "foreign.example"})[0] == 403
            assert request("POST", "/api/studies", headers={"Origin": "https://foreign.example"})[0] == 403
            assert request("POST", "/api/studies", "x", {"Content-Type": "text/plain"})[0] == 415
            app_json = {"Content-Type": "application/json"}
            assert request("POST", "/api/studies", "{}", app_json)[0] == 422
            assert request("POST", "/api/studies", "{", app_json)[0] == 400
            assert request("POST", "/api/studies", " " * (12 * 1024**2 + 1), app_json)[0] == 413

            status, raw, _ = request("GET", "/api/example")
            assert status == 200
            demo = json.loads(raw)
            brief = demo.pop("example_brief")
            args = ["--mode", "hyperdynamic", "--seed", "42", "--json"]
            cli = json.loads(subprocess.check_output([str(BINARY), "study", brief, *args], env=env))
            assert cli == demo, "CLI and studio example disagree"
            payload = {"brief": brief, "mode": "hyperdynamic", "seed": 42}
            status, data, _ = request("POST", "/api/studies", json.dumps(payload), app_json)
            assert status == 200 and json.loads(data) == cli
            payload.update(brief="", mode="static", value=0.9, attachments=[{
                "name": "idea.md", "data": base64.b64encode(brief.encode()).decode()
            }])
            status, data, _ = request("POST", "/api/studies", json.dumps(payload), app_json)
            assert status == 200 and json.loads(data)["profile"]["relative_value"] == 0.9
            assert json.loads(data)["source"]["attachments"] == ["idea.md"]
            check_field_study(request, env)
            check_study_capacity(request, ready, release)
        finally:
            server.terminate()


if __name__ == "__main__":
    with provider_fixture() as fixture:
        check_studio(*fixture)
    print("Studio assets, limits, attachments, CLI parity, concurrent studies, provider errors and slot recovery passed.")

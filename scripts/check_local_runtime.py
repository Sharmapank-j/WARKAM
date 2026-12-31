"""Exercise the real server against a loopback Ollama fixture. No weights or remote traffic."""
from concurrent.futures import ThreadPoolExecutor
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import base64
import json
import os
from pathlib import Path
import socket
import subprocess
import tempfile
import threading
import time
from urllib.error import HTTPError
from urllib.request import Request, urlopen

preview_sent = threading.Event()
finish_preview = threading.Event()
seen_images = []
waiting = threading.Event()
release = threading.Event()
prompts = []
all_turns = []
models = []


class Fixture(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    def respond(self, body):
        data = json.dumps(body).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        try:
            self.wfile.write(data)
        except (BrokenPipeError, ConnectionResetError):
            pass

    def do_GET(self):
        assert self.path == "/api/tags"
        self.respond({"models": [{"name": x} for x in ("first", "second", "wrong")]})

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        if self.path == "/api/show":
            self.respond({"capabilities": ["completion", "vision"] if body["model"] == "first" else ["completion"]})
            return
        assert self.path == "/api/chat"
        user_messages = [m for m in body["messages"] if m["role"] == "user"]
        last_user = user_messages[-1]
        prompt = last_user["content"]
        prompts.append(prompt)
        all_turns.append("\n".join(m["content"] for m in body["messages"] if m["role"] in ("user", "assistant")))
        models.append(body["model"])
        images = last_user.get("images", [])
        if images:
            seen_images.append(images)
        if body.get("stream") and ("live-answers" in prompt or "preview-fixture" in prompt or images):
            self.send_response(200)
            self.send_header("Content-Type", "application/x-ndjson")
            self.send_header("Transfer-Encoding", "chunked")
            self.end_headers()
            def emit(text, done):
                row = (json.dumps({"model":body["model"], "done":done,
                    "message":{"content":text, "thinking":"private reasoning"}}, ensure_ascii=False) + "\n").encode()
                for part in (row[:6], row[6:]):
                    self.wfile.write(("%x\r\n" % len(part)).encode() + part + b"\r\n")
                self.wfile.flush()
            if "preview-fixture" in prompt:
                emit(chr(96)*3 + 'html\n' + """
                    <style>
                      body{padding:24px;background:#f0f4ff;color:#112743}
                      main{margin:auto;max-width:420px;padding:22px;border-radius:20px;background:white}
                      small{color:#516798}h1{font-size:26px;letter-spacing:-1px;margin:8px 0}
                      button{background:#2957dc;color:white;border:0;padding:12px 22px;
                             border-radius:12px;font-weight:bold}
                    </style>
                    <main><small>WARKAM / Studio</small><h1>Sandbox demo</h1>
                    <p>Count <strong id="count">0</strong></p>
                    <button id="add">Add one</button></main>""", False)
                time.sleep(1.6)
                emit("""<script>
                  const count = document.querySelector('#count');
                  document.querySelector('#add').onclick = () => {
                    count.textContent = Number(count.textContent) + 1;
                    console.log("count", count.textContent);
                  };
                  console.log("preview-ready");
                </script>\n""" + chr(96)*3, True)
                self.wfile.write(b"0\r\n\r\n")
                return
            emit("Visible Δ" if images else "Visible Δ[en", False)
            if images:
                time.sleep(1.2)
            else:
                preview_sent.set()
                finish_preview.wait(12)
            emit(" final" if images else "d of text] final [end of text]", True)
            self.wfile.write(b"0\r\n\r\n")
            return
        if "slow-test" in prompt:
            waiting.set()
            release.wait(12)
        name = body["model"]
        reply = "fixture reply"
        if "quality-fixture" in prompt:
            fence = chr(96) * 3
            if "Previous draft failed automated" in prompt:
                reply = fence + "rust\nfn double(n: i32) -> i32 { n * 2 }\n" + fence
            else:
                reply = fence + "rust\nfn double(n: i32) -> i32 { todo!() }\n" + fence + "\nAll tests passed."
        self.respond({"model": "other" if name == "wrong" else name,
                      "message": {"content": reply}})


def call(path, payload=None, expected=200, project="default"):
    body = None if payload is None else json.dumps(payload).encode()
    req = Request(url + "/api/" + path, body, {"Content-Type": "application/json", "X-Warkam-Project": project})
    try:
        with urlopen(req, timeout=15) as response:
            assert response.status == expected, (path, response.status, expected)
            return json.load(response)
    except HTTPError as exc:
        assert exc.code == expected, (path, exc.code, exc.read())
        return None


def run_checks():
    for key, value in [("Origin", "https://other.invalid"), ("Host", "other.invalid"),
                       ("Sec-Fetch-Site", "cross-site"), ("Origin", "null")]:
        try:
            urlopen(Request(url + "/api/status", headers={key: value}), timeout=5)
            raise AssertionError(f"accepted unexpected {key}")
        except HTTPError as exc:
            assert exc.code == 403
    call("models/cloud/policy", {"allow_cloud": True}, 400)
    call("models/cloud/policy", {"allow_cloud": True, "cost_limit_usd": -1}, 400)
    assert not call("models/cloud")["allow_cloud"]
    print("PASS same-origin API and zero spend")
    wat = ('(module (func $helper (param i32)) '
           '(func (export "add") (param i32 i32) (result i32) local.get 0 local.get 1 i32.add))')
    exports = call("sandbox/wasm/inspect", {"wat": wat})["exports"]
    assert exports == [{"name":"add", "params":["i32", "i32"], "results":["i32"]}], exports
    args = list(range(1, len(exports[0]["params"]) + 1))
    payload = {"wat":wat, "args":args, "export":exports[0]["name"]}
    assert call("sandbox/wasm", payload)["results"] == [3]
    call("sandbox/wasm", dict(payload, args=[1,2,3]), 400)
    call("sandbox/wasm", dict(payload, module_base64=""), 400)
    print("PASS WAT export inspection, sandbox execution and argument validation")
    assert call("models/local")["models"] == ["first", "second", "wrong"]
    call("models/local", {"name": "absent"}, 404)
    assert call("models/local", {"name": "second"})["model"] == "second"
    call("models/local", {"name": "wrong"}, 400)
    catalog = call("skills")
    assert len(catalog["skills"]) == 50 and catalog["limit"] == 4
    assert all(set(s) == {"id", "stage", "name"} for s in catalog["skills"])
    for ids in [["unknown"], ["ocr", "ocr"], ["debug", "quiz", "legal", "risk", "summary"]]:
        call("tasks", {"objective": "Explain", "skills": ids}, 400)
    single = {"objective": "Review this code and write tests", "max_inference_calls": 1,
              "preferred_provider": "ollama-local"}
    for options, expected in [({}, ["code-review", "test-design"]),
                              ({"objective": "My app keeps crashing"}, ["debug", "test-design"]),
                              ({"objective": "Write a short formal email"}, ["email"]),
                              ({"skills": ["quiz", "extract"]}, ["extract", "quiz"]),
                              ({"skills": []}, []), ({"objective": "Hello"}, [])]:
        before = len(prompts)
        run = call("tasks", {**single, **options})
        plan = call("tasks/" + run["task"]["id"] + "/trace")["skills"]
        assert len(prompts) == before + 1
        selected = [s["id"] for s in plan["steps"]]
        assert selected == expected or (plan["reason"] == "resource_limit" and
                                        len(selected) == 1 and selected[0] in expected), plan
        applied = run["task"]["inference_config"].get("applied_skills", [])
        assert applied == [s["name"] for s in plan["steps"]]
        assert ("Task guidance only." in prompts[-1]) == bool(expected)
        assert ("Trace changed paths" in prompts[-1]) == ("code-review" in selected)
        assert ("plausible distractors" in prompts[-1]) == ("quiz" in selected)
    print("PASS skill metadata, automatic composition, override, disable and task isolation")
    quality = dict(single, objective="Write a Rust function to double an integer, quality-fixture", mode="quick")
    before = len(prompts)
    flagged = call("tasks", quality)
    assert len(prompts) == before + 1
    assert "Verification pending" in flagged["output_text"]
    assert flagged["proof"]["status"] != "verified_complete"
    before = len(prompts)
    repaired = call("tasks", dict(quality, max_inference_calls=2))
    assert len(prompts) == before + 2
    assert "previous_draft" in prompts[-1] and "todo!()" in prompts[-1]
    assert "n * 2" in repaired["output_text"] and "tests passed" not in repaired["output_text"]
    assert "todo!()" not in json.dumps(call("tasks/" + repaired["task"]["id"] + "/trace"))
    print("PASS coding evidence warning, guarded correction, clean trace and call budget")
    req = {"objective": "Explain design and psychology", "history": "prior-message",
           "mode": "deep", "preferred_provider": "ollama-local"}
    call("models/specialists", {"models": ["first", "first"]}, 400)
    call("models/specialists", {"models": ["first", "second"]})
    start = len(prompts)
    result = call("tasks", dict(req, skills=["compare", "critique"]))
    assert "Evaluate candidates against identical" in prompts[start]
    assert "Evaluate candidates against identical" in prompts[-1]
    assert result["inference_model"] == "second"
    assert result["proof"]["status"] != "verified_complete"
    assert len(prompts) - start == 3, prompts[start:]
    assert models[start:] == ["first", "second", "second"], models
    trace_url = "tasks/" + result["task"]["id"] + "/trace"
    trace = call(trace_url)
    assert trace["plan"] == {"reviewers": 2, "reason": "eligible"}
    assert trace["calls"] == 3 and trace["task_id"] == result["task"]["id"]
    assert trace["steps"][0]["sequence"] == trace["total"]
    assert "prior-message" not in json.dumps(trace) and "fixture reply" not in json.dumps(trace)
    call("models/specialists", {"models": []})
    assert "prior-message" in all_turns[-1] and "fixture reply" in prompts[-1]
    assert "prior-message" not in result["task"]["objective"]
    print("PASS model switch, invalid selection, two role calls, synthesis and history")
    flow = trace["blood"]
    assert flow["received"] == flow["synthesis_notes"] == 2 and flow["withheld"] == 0
    assert flow["bytes"] > 0 and flow["peer_transfers"] == int(flow["mode"] == "peer_review")
    assert "Peer finding" not in prompts[start]
    assert ("Peer finding" in prompts[start + 1]) == (flow["mode"] == "peer_review")
    assert "specialist_1" in prompts[start + 2] and "specialist_2" in prompts[start + 2]
    before = len(prompts)
    independent = call("tasks", dict(req, peer_feedback=False, max_inference_calls=3))
    assert len(prompts) == before + 3 and "Peer finding" not in prompts[before + 1]
    separate = call("tasks/" + independent["task"]["id"] + "/trace")["blood"]
    assert separate["mode"] == "independent" and separate["peer_transfers"] == 0
    assert separate["synthesis_notes"] == 2 and "fixture reply" not in json.dumps(separate)
    print("PASS BLOOD task-scoped peer feedback, independent reviews and content-free counters")
    task = result["task"]
    session = task["session_id"]
    call("tasks", dict(req, session=session, objective="Compare the options"))
    assert len([m for m in call("conversations")["messages"] if m["session"] == session]) == 2
    call("projects", {"name": "../other"}, 400)
    call("projects", {"name": "studio"})
    assert "studio" in call("projects")["names"]
    call("models/cloud/policy", {"allow_cloud": True, "cost_limit_usd": 1}, 400, "studio")
    call("browser/state", expected=403, project="studio")
    assert call("conversations", project="studio")["messages"] == []
    call("tasks", dict(req, session=session), 400, "studio")
    assert not call("status", project="studio")["memory_count"]
    call("tasks", dict(req, objective="studio-only"), project="studio")
    assert all(t["objective"] != "studio-only" for t in call("tasks")["tasks"])
    call(trace_url, expected=404, project="studio")
    for cap in (0, 100000):
        call("tasks", dict(req, max_inference_calls=cap), 400)
    for cap in (1, 2, 3):
        start = len(prompts)
        limited = call("tasks", dict(req, max_inference_calls=cap))
        usage = call("tasks/" + limited["task"]["id"] + "/trace")
        assert len(prompts) - start == usage["calls"] == usage["limit"] == cap
        assert usage["plan"]["reviewers"] == cap - 1
        assert limited["output_text"] == "fixture reply"
        assert limited["proof"]["status"] != "verified_complete"
    for cap in (1, 2, 3):
        start = len(prompts)
        auto = call("tasks", dict(req, mode="auto_adaptive", max_inference_calls=cap))
        usage = call("tasks/" + auto["task"]["id"] + "/trace")
        assert len(prompts) - start == usage["calls"] <= cap
        assert not usage["running"] and not usage["team_active"]
        assert usage["calls"] == (3 if auto["task"]["squads"] else 1)
        assert [s["sequence"] for s in usage["steps"]] == list(range(
            usage["total"], max(usage["total"] - 100, 0), -1))
        assert "fixture reply" not in json.dumps(usage)
    call("tasks/" + task["id"] + "/directives", {
        "kind": "throttle_concurrency", "max_workers": 1, "max_local_inference": 1,
        "reason": "completed task"}, 409)
    assert call(trace_url) == trace
    print("PASS 1/2/3-call limits, final answer reservation, trace scope and payload exclusion")
    print("PASS project separation and session continuation")
    endpoint = "tasks/" + task["id"] + "/reviews"
    review = dict(reviewer="Fixture reviewer", basis="Checked synthetic evidence", decision="revise")
    call(endpoint, dict(review, attestation="stale"), 400)
    call(endpoint, dict(review, attestation=result["proof"]["attestation_sha256"]))
    assert call(endpoint)["entries"][0]["outcome"] == "revise"
    assert call(endpoint, project="studio")["entries"] == []
    assert call("tasks/" + task["id"])["verified_result"] == result["proof"]
    print("PASS review binding, audit isolation and unchanged verdict")
    png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="
    assert not call("models/vision")["vision"]
    image_req = dict(req, images=[png], objective="Describe this picture")
    call("tasks", image_req, 400)
    call("models/local", {"name":"first"})
    assert call("models/vision")["vision"]
    call("tasks", dict(image_req, images=["not valid image data"]), 400)
    call("tasks", dict(image_req, images=[png] * 4), 400)
    call("tasks", dict(image_req, preferred_provider="pocketnpu"), 400)
    image_result = call("tasks",image_req)
    assert seen_images == [[png]] and png not in json.dumps(image_result)
    assert image_result["task"]["inference_config"]["applied_skills"] == ["Visual interpretation"]
    read_image = call("tasks", dict(image_req, objective="Read this and make flash cards"))
    assert "Image transcription" in read_image["task"]["inference_config"]["applied_skills"]
    assert "Read visible content" in prompts[-1]
    assert png not in json.dumps(call("conversations"))
    print("PASS image transport, capability checks, bad image rejection and history exclusion")
    stream_id = call("tasks",dict(req, objective="live-answers", async_run=True, preview=True),202)["task_id"]
    try:
        assert preview_sent.wait(5)
        for _ in range(2):
            preview_req = Request(url + "/api/tasks/" + stream_id + "/stream?project=default&preview=true",
                                  headers={"X-Warkam-Project":"default"})
            with urlopen(preview_req,timeout=4) as response:
                for line in response:
                    if line.startswith(b"event: preview"):
                        event = json.loads(next(response)[5:])
                        assert event == {"delta":"Visible Δ","task_id":stream_id}
                        break
                else:
                    raise AssertionError("Missing partial answer before completion")
        trace = call("tasks/" + stream_id + "/trace")
        assert trace["running"] and "Visible" not in json.dumps(trace)
    finally:
        finish_preview.set()
    for _ in range(100):
        if not call("tasks/" + stream_id + "/trace")["running"]:
            break
        time.sleep(.05)
    generated = call("tasks/" + stream_id)
    assert generated["output_summary"] == "Visible Δ final" and "private reasoning" not in json.dumps(generated)
    call("models/local", {"name":"second"})
    stored = next(row for row in call("conversations")["messages"] if row["id"] == stream_id)
    assert stored["answer"] == "Visible Δ final", stored["answer"]
    print("PASS split marker filtering in live NDJSON, replay, final answer and history")
    call("models/gguf", {"name": "../file.gguf"}, 404)
    call("models/gguf", {"name": "bad.gguf"}, 400)
    assert call("models/gguf", {"name": "fixture.gguf"})["model"] == "fixture.gguf"
    assert call("tasks", dict(req, preferred_provider="pocketnpu", mode="quick"))["inference_model"] == "fixture.gguf"
    print("PASS GGUF path, header rejection and simulated PocketNPU invocation")
    def upload(kind, name, data, expected=201):
        request = Request(url + "/api/resources/" + kind + "?name=" + name, data,
                          {"Content-Type": "application/octet-stream", "X-Warkam-Project": "default"})
        try:
            with urlopen(request, timeout=40) as response:
                assert response.status == expected
        except HTTPError as exc:
            assert exc.code == expected, (exc.code, exc.read())

    def remove(kind, name, expected=200):
        request = Request(url + "/api/resources/" + kind, json.dumps({"name": name}).encode(),
                          {"Content-Type": "application/json", "X-Warkam-Project": "default"}, method="DELETE")
        try:
            with urlopen(request, timeout=10) as response:
                assert response.status == expected
        except HTTPError as exc:
            assert exc.code == expected, (exc.code, exc.read())

    data = b"GGUF" + bytes([3, 0, 0, 0]) + bytes(2**21)
    upload("models", "test.gguf", b"not-a-model", 400)
    upload("models", "..%2Fescape.gguf", data[:24], 400)
    upload("models", "test.gguf", data)
    upload("models", "test.gguf", data[:24], 400)
    assert "test.gguf" not in call("models/gguf", project="studio")["models"]
    assert call("models/gguf")["sizes"]["test.gguf"] == len(data)
    download = "models/download/test.gguf"
    with urlopen(url + "/api/" + download + "?project=default", timeout=5) as response:
        assert response.headers["Content-Disposition"] == "attachment"
        assert int(response.headers["Content-Length"]) == len(data)
        assert response.read() == data
    call(download, expected=404, project="studio")
    call(download + "?project=studio", expected=400)
    call("models/download/..%2Ftest.gguf", expected=404)
    call("models/download/bad.gguf", expected=400)
    print("PASS byte-exact GGUF download, project and path checks")
    call("models/gguf", {"name":"test.gguf", "engine":"pocketnpu"})
    remove("models", "test.gguf", 400)
    remove("active","pocketnpu")
    remove("models","test.gguf")
    call(download, expected=404)
    assert "test.gguf" not in call("models/gguf")["models"]
    upload("runtimes","llama-cpp",data[:24],400)
    print("PASS model import above 2 MiB, invalid data, traversal, duplicates, isolation, unload and delete")
    if os.getenv("TEST_LLAMA_ARCHIVE") and os.getenv("TEST_GGUF"):
        upload("runtimes", "llama-cpp", Path(os.environ["TEST_LLAMA_ARCHIVE"]).read_bytes())
        upload("models", "synthetic.gguf", Path(os.environ["TEST_GGUF"]).read_bytes())
        call("models/gguf", {"name":"synthetic.gguf","engine":"llama-cpp"})
        outcome = call("tasks", dict(req, mode="quick", preferred_provider="llama-cpp"))
        assert outcome["inference_provider"]=="llama-cpp" and outcome["output_text"].strip()
        remove("runtimes","llama-cpp",400)
        remove("active","llama-cpp")
        remove("runtimes","llama-cpp")
        remove("models","synthetic.gguf")
        print("PASS native llama.cpp process, verified install, GGUF inference and cleanup")
    accepted = call("tasks", dict(req, objective="slow-test isolated", async_run=True), 202)
    active_id = accepted["task_id"]
    path = "tasks/" + active_id
    assert waiting.wait(5)
    try:
        assert call("status")["active_task"] == active_id
        assert call("status", project="studio")["active_task"] is None
        assert call(path + "/trace")["calls"] == 1
        # A second project shares the same model lane. Queued cancellation spends no calls.
        queued = call("tasks", dict(req, objective="queued", async_run=True), 202, "studio")
        queued_path = "tasks/" + queued["task_id"]
        time.sleep(.12)
        assert call(queued_path + "/trace", project="studio")["calls"] == 0
        assert call(queued_path + "/cancel", {}, 200, "studio")["current_state"] == "cancelled"
        assert call("status")["active_task"] == active_id
        call(path + "/stream", expected=404, project="studio")
        call(path + "/stream?project=studio", expected=400)
        call(path + "/cancel", {}, 404, "studio")
        stream = Request(url + "/api/" + path + "/stream?project=default",
                         headers={"Last-Event-ID": "2"})
        with urlopen(stream, timeout=3) as response:
            assert response.headers.get_content_type() == "text/event-stream"
            data = next(line for line in response if line.startswith(b"data:"))
            assert json.loads(data[5:])["sequence"] == 3
            assert b"slow-test" not in data
        assert call(path + "/cancel", {})["current_state"] == "cancelled"
        assert not call("security/emergency-stop")["active"]
        assert not release.is_set()
    finally:
        release.set()
    assert call(path)["verified_result"] is None
    assert call(path)["current_state"] == "cancelled"
    call(path + "/cancel", {}, 409)
    print("PASS live status, scoped replay and task-only stop while the provider is blocked")
    waiting.clear()
    release.clear()
    with ThreadPoolExecutor(1) as executor:
        pending = executor.submit(call, "tasks", dict(req, objective="slow-test"), 423)
        assert waiting.wait(5), "Slow provider was never reached"
        try:
            assert call("security/emergency-stop", {"active": True})["active"]
            pending.result(timeout=4)
            assert call("security/emergency-stop", project="studio")["active"]
            assert not release.is_set()
            assert any(t["state"] == "cancelled" for t in call("tasks")["tasks"])
        finally:
            release.set()
    assert not call("security/emergency-stop", {"active": False})["active"]
    print("PASS in-flight stop and reset")
    before = call("status")
    assert call("demo", {})["passed"] == 7
    after = call("status")
    for key in ("tasks_count", "memory_count", "knowledge_nodes", "experience_count"):
        assert before[key] == after[key], key
    print("PASS demo isolation")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp, ThreadingHTTPServer(("127.0.0.1", 0), Fixture) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            addr = "127.0.0.1:" + str(sock.getsockname()[1])
        url = "http://" + addr
        env = dict(os.environ, WARKAM_OLLAMA_ENDPOINT="http://127.0.0.1:" + str(server.server_port))
        folder = Path(tmp) / "models"
        folder.mkdir()
        (folder / "bad.gguf").write_bytes(b"invalid!")
        (folder / "fixture.gguf").write_bytes(b"GGUF" + (3).to_bytes(4, "little"))
        runner = Path(tmp) / "fixture"
        runner.write_text("""#!/usr/bin/env python3
import sys,json
assert sys.argv[sys.argv.index("--model")+1].endswith(("/fixture.gguf", "/test.gguf"))
assert int(sys.argv[sys.argv.index("--ctx")+1]) > int(sys.argv[sys.argv.index("--max-tokens")+1])
print(json.dumps(dict(text="fixture reply")))
""")
        runner.chmod(0o700)
        env["WARKAM_POCKETNPU_BIN"] = str(runner)
        binary = Path(os.environ.get("CARGO_TARGET_DIR", "target")).resolve() / "debug" / "warkam"
        cmd = [binary, "--data-dir", tmp, "serve", "--bind", addr]
        with subprocess.Popen(cmd, env=env) as proc:
            try:
                for _ in range(100):
                    if proc.poll() is not None:
                        raise RuntimeError("WARKAM exited during startup")
                    try:
                        if call("health")["product"] == "WARKAM":
                            break
                    except OSError:
                        time.sleep(0.1)
                run_checks()
                if os.getenv("CHECK_CHAT") == "1":
                    from check_chat import check_chat
                    waiting.clear()
                    release.clear()
                    try:
                        check_chat(url)
                        selected = [p for p in prompts if "Explain typography" in p and
                                    "Trace changed paths" in p and "Task guidance only." in p]
                        assert len(selected) >= 2, "Both browser sizes should submit selected skills"
                        assert any(len(batch) == 2 and all(
                            base64.b64decode(image).startswith(bytes([255,216,255])) for image in batch
                        ) for batch in seen_images), "Expected one video still and one photo, both sent as JPEGs"
                        assert not any("Rank concrete defects" in prompt and "PulseFlow" in prompt for prompt in prompts)
                        assert waiting.is_set()
                        assert not call("security/emergency-stop")["active"]
                        assert sum("slow-test-browser" in p for p in prompts) == 1
                    finally:
                        release.set()
            finally:
                release.set()
                proc.terminate()
        with subprocess.Popen(cmd, env=env) as restarted:
            try:
                for _ in range(100):
                    try:
                        if call("health")["product"] == "WARKAM":
                            break
                    except OSError:
                        time.sleep(.1)
                assert call("conversations", project="studio")["messages"][0]["objective"] == "studio-only"
                assert len(call("conversations")["messages"]) >= 2
                print("PASS project history after process restart")
            finally:
                restarted.terminate()
                server.shutdown()

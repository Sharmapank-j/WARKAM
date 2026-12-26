"""Exercise the real server against a loopback Ollama fixture. No weights or remote traffic."""
from concurrent.futures import ThreadPoolExecutor
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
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

waiting = threading.Event()
release = threading.Event()
prompts = []


class Fixture(BaseHTTPRequestHandler):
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
        assert self.path == "/api/chat"
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        prompt = body["messages"][0]["content"]
        prompts.append(prompt)
        if "slow-test" in prompt:
            waiting.set()
            release.wait(12)
        name = body["model"]
        self.respond({"model": "other" if name == "wrong" else name,
                      "message": {"content": "fixture reply"}})


def call(path, payload=None, expected=200):
    body = None if payload is None else json.dumps(payload).encode()
    req = Request(url + "/api/" + path, body, {"Content-Type": "application/json"})
    try:
        with urlopen(req, timeout=15) as response:
            assert response.status == expected, (path, response.status, expected)
            return json.load(response)
    except HTTPError as exc:
        assert exc.code == expected, (path, exc.code, exc.read())
        return None


def run_checks():
    assert call("models/local")["models"] == ["first", "second", "wrong"]
    call("models/local", {"name": "absent"}, 404)
    assert call("models/local", {"name": "second"})["model"] == "second"
    call("models/local", {"name": "wrong"}, 400)
    req = {"objective": "Explain design and psychology", "history": "prior-message",
           "mode": "deep", "preferred_provider": "ollama-local"}
    start = len(prompts)
    result = call("tasks", req)
    assert result["inference_model"] == "second"
    assert result["proof"]["status"] != "verified_complete"
    assert len(prompts) - start == 3, prompts[start:]
    assert "prior-message" in prompts[-1] and "fixture reply" in prompts[-1]
    assert "prior-message" not in result["task"]["objective"]
    print("PASS model switch, invalid selection, two role calls, synthesis and history")
    with ThreadPoolExecutor(1) as executor:
        pending = executor.submit(call, "tasks", dict(req, objective="slow-test"), 423)
        assert waiting.wait(5), "Slow provider was never reached"
        try:
            assert call("security/emergency-stop", {"active": True})["active"]
            pending.result(timeout=4)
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
                    check_chat(url)
            finally:
                release.set()
                proc.terminate()
                server.shutdown()

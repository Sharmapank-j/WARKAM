"""Smoke check of an installed and running WARKAM debug app on one authorized ARM64 device.

Default mode performs read-only checks over `adb forward`.
Pass `--full-v02` to also verify v0.2 async execution, SSE event streaming,
rejection of stale Observer directives, and blackboard inspection.
Pass `--base-url http://127.0.0.1:<port>` to run the HTTP checks directly
against a local `warkam serve` instance without ADB.
"""
import argparse
import json
import subprocess
from urllib.error import HTTPError
from urllib.request import Request, urlopen


def adb(*args):
    return subprocess.check_output(["adb", *args], text=True, timeout=15).strip()


def http_json(url, payload=None, expected_status=200, project="default"):
    data = None if payload is None else json.dumps(payload).encode("utf-8")
    headers = {"X-Warkam-Project": project}
    if data is not None:
        headers["Content-Type"] = "application/json"
    req = Request(url, data=data, headers=headers)
    with urlopen(req, timeout=15) as response:
        assert response.status == expected_status, (url, response.status, expected_status)
        return json.load(response)


def verify_http(base, full_v02=False):
    body = http_json(base + "/api/health")
    assert body["product"] == "WARKAM" and body["status"] == "ok", body
    assert body["ui_bundle"] == "react-vite-dist", body

    info = http_json(base + "/api/hardware")
    assert "snapshot" in info and "elastic_plan" in info, info
    plan = info["elastic_plan"]
    assert "max_concurrent_local_inference" in plan, plan
    assert "max_parallel_workers" in plan, plan

    with urlopen(base + "/", timeout=10) as response:
        assert b'id="root"' in response.read()

    if not full_v02:
        print("PASS ARM64 app process, loopback health, resource plan and UI bundle")
        return

    accepted = http_json(
        base + "/api/tasks",
        payload={
            "objective": "Verify Android v0.2 multi-agent runtime readiness",
            "async_run": True,
        },
        expected_status=202,
    )
    task_id = accepted["task_id"]
    assert task_id.startswith("tsk_"), accepted

    stream_url = f"{base}/api/tasks/{task_id}/stream?project=default&after_sequence=0"
    with urlopen(Request(stream_url, headers={"Accept": "text/event-stream"}), timeout=30) as sse:
        assert sse.status == 200
        ctype = sse.headers.get("Content-Type", "")
        assert "text/event-stream" in ctype, ctype
        saw_end = False
        for raw in sse:
            line = raw.decode("utf-8", errors="replace").strip()
            if line == "event: end":
                saw_end = True
                break
        assert saw_end, "SSE stream closed without terminal event: end"

    # Once an end frame arrives the server must refuse stale controls.
    try:
        http_json(f"{base}/api/tasks/{task_id}/directives", {
            "kind": "throttle_concurrency", "max_workers": 1,
            "max_local_inference": 1, "reason": "stale control test",
        })
        raise AssertionError("Accepted a directive after task completion")
    except HTTPError as error:
        assert error.code == 409, error
    board = http_json(f"{base}/api/tasks/{task_id}/blackboard")
    assert isinstance(board.get("artifacts"), list), board
    assert isinstance(board.get("conflicts"), list), board

    print(
        f"PASS v0.2 Android smoke check (task={task_id}, "
        f"artifacts={len(board['artifacts'])}, "
        f"max_local_inf={plan['max_concurrent_local_inference']}, "
        f"max_workers={plan['max_parallel_workers']})"
    )


def check(full_v02=False, base_url=None):
    if base_url:
        verify_http(base_url.rstrip("/"), full_v02=full_v02)
        return

    if adb("get-state") != "device":
        raise RuntimeError("Select one authorized device using ANDROID_SERIAL")
    if "arm64-v8a" not in adb("shell", "getprop", "ro.product.cpu.abilist").split(","):
        raise RuntimeError("The debug APK requires ARM64")
    if not adb("shell", "pidof", "com.warkam.app"):
        raise RuntimeError("Open the installed app and start the local runtime")
    port = adb("forward", "tcp:0", "tcp:18787")
    if not port.isdecimal():
        raise RuntimeError("No temporary local port")
    try:
        verify_http("http://127.0.0.1:" + port, full_v02=full_v02)
    finally:
        adb("forward", "--remove", "tcp:" + port)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Verify WARKAM Android runtime over ADB.")
    parser.add_argument(
        "--full-v02",
        action="store_true",
        help="Also verify v0.2 async task execution, directives, SSE streaming, and blackboard.",
    )
    parser.add_argument(
        "--base-url",
        help="Run HTTP checks directly against a local WARKAM server URL instead of ADB.",
    )
    args = parser.parse_args()
    check(full_v02=args.full_v02, base_url=args.base_url)

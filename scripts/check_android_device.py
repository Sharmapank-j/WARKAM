"""Read-only smoke check of an already installed and running WARKAM debug app on one authorized ARM64 device."""
import json
import subprocess
from urllib.request import urlopen


def adb(*args):
    return subprocess.check_output(["adb", *args], text=True, timeout=15).strip()


def check():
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
        base = "http://127.0.0.1:" + port
        with urlopen(base + "/api/health", timeout=10) as response:
            body = json.load(response)
            assert body["product"] == "WARKAM" and body["status"] == "ok"
            assert body["ui_bundle"] == "react-vite-dist"
        with urlopen(base + "/api/hardware", timeout=10) as response:
            info = json.load(response)
            assert "snapshot" in info and "elastic_plan" in info
        with urlopen(base + "/", timeout=10) as response:
            assert b'id="root"' in response.read()
        print("PASS ARM64 app process, loopback health, resource plan and UI bundle")
    finally:
        adb("forward", "--remove", "tcp:" + port)


if __name__ == "__main__":
    check()

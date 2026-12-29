"""Package the native runtime, offline web bundle and launchers. Smoke-test the extracted archive."""
import json
from pathlib import Path
import platform
import shutil
import socket
import stat
import subprocess
import tempfile
import time
from urllib.request import urlopen
import zipfile

windows = platform.system() == "Windows"
binary = "warkam.exe" if windows else "warkam"
launcher = "Start.cmd" if windows else ("Start.command" if platform.system() == "Darwin" else "Start.sh")
archive = Path(f"warkam-{platform.system()}-{platform.machine()}.zip")
with tempfile.TemporaryDirectory() as temp:
    root = Path(temp) / "WARKAM"
    shutil.copytree("web/dist", root / "web")
    shutil.copy2(Path("target/release") / binary, root / binary)
    for doc in ["README.md", "SECURITY.md", "CHANGELOG.md", "LICENSE"]:
        if Path(doc).is_file():
            shutil.copy2(doc, root / doc)
    if windows:
        script = r"""@echo off
cd /d "%~dp0"
echo Open http://127.0.0.1:8787 in your browser after the runtime starts.
warkam.exe --data-dir "%LOCALAPPDATA%\WARKAM" serve --bind 127.0.0.1:8787 --web-dir web
pause
"""
    else:
        script = """#!/bin/sh
set -eu
cd "$(dirname "$0")"
echo 'Open http://127.0.0.1:8787 in your browser after the runtime starts.'
exec ./warkam --data-dir "$HOME/.local/share/warkam" serve --bind 127.0.0.1:8787 --web-dir web
"""
    (root / launcher).write_text(script)
    (root / launcher).chmod(0o755)
    (root / "README.txt").write_text(
        f"Extract the entire folder and run {launcher}. Keep the console open. Stop with Ctrl+C.\n"
        "This is an unsigned local build. Use a private device. See SECURITY.md to enable WARKAM_API_TOKEN.\n"
        "Local neural inference requires a separate engine and compatible model weights.\n")
    with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as z:
        for file in sorted(root.rglob("*")):
            if file.is_file():
                z.write(file, file.relative_to(temp))
    out = Path(temp) / "smoke test"
    with zipfile.ZipFile(archive) as z:
        z.extractall(out)
        if not windows:
            for name in [binary, launcher]:
                entry = z.getinfo("WARKAM/" + name)
                assert entry.external_attr >> 16 & stat.S_IXUSR
                (out / entry.filename).chmod(0o755)
    cwd = out / "WARKAM"
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        addr = "127.0.0.1:" + str(sock.getsockname()[1])
    with subprocess.Popen([str(cwd / binary), "--data-dir", str(out / "data"), "serve",
                           "--bind", addr, "--web-dir", "web"], cwd=cwd) as server:
        try:
            for _ in range(200):
                if server.poll() is not None:
                    raise RuntimeError("Packaged runtime failed to start")
                try:
                    with urlopen("http://" + addr + "/api/health", timeout=3) as r:
                        assert json.load(r)["ui_bundle"] == "react-vite-dist"
                    break
                except OSError:
                    time.sleep(.1)
            else:
                raise RuntimeError("Packaged backend did not become healthy")
            with urlopen("http://" + addr + "/", timeout=5) as r:
                assert b'id="root"' in r.read()
            print("PASS extracted native runtime and UI", archive)
        finally:
            server.terminate()

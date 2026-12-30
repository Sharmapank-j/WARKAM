"""Check package version parity, then validate the exact release set before publication."""
import json
from pathlib import Path
import re
import shutil
import sys
import tarfile
import tomllib
from zipfile import ZipFile


def require(ok, label):
    if not ok:
        raise ValueError(label)


def version():
    tag = Path("releases/prerelease.txt").read_text().strip()
    require(re.fullmatch(r"v\d+\.\d+\.\d+(?:-(?:alpha|beta|rc)\.\d+)?", tag), "invalid tag")
    require(Path(f"releases/{tag}.md").is_file(), "missing notes")
    v = tag[1:]
    manifest = tomllib.loads(Path("Cargo.toml").read_text())
    require(manifest["workspace"]["package"]["version"] == v, "workspace version")
    lock = tomllib.loads(Path("Cargo.lock").read_text())
    # GHSA-g4v2-cjqp-rfmq (affected 0.41.0..=1.0.0) and Wasmi 2.0.6 fixes. Fail closed on a downgrade or unreviewed line.
    engines = [p["version"] for p in lock["package"] if p["name"] == "wasmi"]
    approved = manifest["workspace"]["dependencies"]["wasmi"]
    require(engines == [approved] and re.fullmatch(r"2\.0\.\d+", approved)
            and int(approved.rsplit(".", 1)[1]) >= 6, "review the locked Wasmi release before packaging")
    local = [p["version"] for p in lock["package"] if p["name"].startswith("warkam-")]
    require(local == [v] * len(manifest["workspace"]["members"]), "Rust crate versions")
    for filename in ["web/package.json", "web/package-lock.json"]:
        require(json.loads(Path(filename).read_text())["version"] == v, filename)
    require(f'versionName = "{v}"' in Path("android/app/build.gradle.kts").read_text(), "Android version")
    return tag


def inspect(assets, tag):
    prefix = f"warkam-{tag}-"
    desktop = {"x86_64-unknown-linux-gnu.zip": "Start.sh", "x86_64-pc-windows-msvc.zip": "Start.cmd",
               "aarch64-apple-darwin.zip": "Start.command"}
    tarballs = {"aarch64-linux-android.tar.gz": prefix + "aarch64-linux-android/web/dist/index.html",
                "web-dist.tar.gz": "dist/index.html"}
    apks = {"android-arm64-debug.apk", "android-arm64-engines-debug.apk"}
    expected = set(desktop) | set(tarballs) | apks
    out = Path("final-assets")
    out.mkdir()
    for asset in sorted(expected):
        matches = list(assets.rglob(prefix + asset))
        require(len(matches) == 1, f"missing or duplicate {asset}")
        path = matches[0]
        if asset in tarballs:
            with tarfile.open(path) as archive:
                require(tarballs[asset] in archive.getnames(), asset)
                if asset.startswith("aarch64"):
                    require(tarballs[asset].split("/")[0] + "/warkam" in archive.getnames(), asset)
        else:
            with ZipFile(path) as archive:
                require(archive.testzip() is None, f"damaged {asset}")
                members = set(archive.namelist())
                if asset in apks:
                    base = "lib/arm64-v8a/"
                    require(base + "libwarkam_server.so" in members, asset)
                    require("assets/web/index.html" in members, asset)
                    for lib in ("libllama_completion.so", "libllama-completion-impl.so", "libpocketnpu.so"):
                        require((base + lib in members) == ("-engines-" in asset), f"{asset} {lib}")
                else:
                    binary = "warkam.exe" if "windows" in asset else "warkam"
                    for name in (binary, desktop[asset], "web/index.html"):
                        require("WARKAM/" + name in members, f"{asset} {name}")
        shutil.copyfile(path, out / path.name)


if __name__ == "__main__":
    tag = version()
    if len(sys.argv) == 2:
        inspect(Path(sys.argv[1]), tag)
    print(tag)

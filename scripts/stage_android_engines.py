"""Bundle verified ARM64 CLI releases and their notices in the Android app."""
import argparse
import hashlib
import json
from pathlib import Path
import tarfile
from urllib.request import urlopen
from zipfile import ZipFile
import tempfile


def stage(output, cache):
    libs = output / "jniLibs/arm64-v8a"
    licenses = output / "assets/engine-licenses"
    for path in (libs, licenses, cache):
        path.mkdir(parents=True, exist_ok=True)

    packages = json.loads(Path("crates/warkam-cli/src/engines.json").read_text())
    for package in packages:
        if package["os"] != "android" or package["arch"] != "aarch64":
            continue
        name = package["id"]
        archive = cache / name
        if not archive.exists():
            with urlopen(package["url"], timeout=120) as response:
                data = response.read(package["size"] + 1)
            archive.write_bytes(data)
        if hashlib.sha256(archive.read_bytes()).hexdigest() != package["sha256"]:
            raise ValueError(f"Release checksum mismatch for {name}")
        if name == "pocketnpu":
            with ZipFile(archive) as z:
                (libs / "libpocketnpu.so").write_bytes(z.read("pocketnpu"))
                for notice in ("LICENSE-APACHE", "LICENSE-MIT", "NOTICE.txt"):
                    (licenses / ("pocketnpu-" + notice)).write_bytes(z.read(notice))
        elif name == "llama-cpp":
            keep = {"libllama-completion-impl.so", "libllama-common.so", "libllama.so",
                    "libggml.so", "libggml-base.so", "llama-completion", "LICENSE"}
            with tarfile.open(archive) as tar:
                for entry in tar:
                    leaf = Path(entry.name).name
                    if not entry.isfile() or not (leaf in keep or
                        (leaf.startswith("libggml-cpu-android_") and leaf.endswith(".so"))):
                        continue
                    dest = libs / leaf
                    if leaf == "LICENSE":
                        dest = licenses / "llama-LICENSE"
                    elif leaf == "llama-completion":
                        dest = libs / "libllama_completion.so"
                    with tar.extractfile(entry) as stream:
                        dest.write_bytes(stream.read())
                    keep.discard(leaf)
            if keep or not list(libs.glob("libggml-cpu-*.so")):
                raise ValueError(f"Incomplete ARM64 package. Missing {keep} or CPU backend")
    for cli in ("libpocketnpu.so", "libllama_completion.so"):
        (libs / cli).chmod(0o755)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, default=Path("android/app/src/main"))
    parser.add_argument("--cache", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as temp:
        stage(args.output, args.cache or Path(temp))

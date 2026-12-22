#!/usr/bin/env python3
"""Optional Windows GNU linker wrapper pairing Android NDK ld.lld.exe with rust-mingw CRT objects.

Used when rust-mingw's bundled dlltool.exe lacks GNU `as.exe` and GNU `ld.exe` 2.44 mis-links
llvm-dlltool.exe short import libraries. See docs/development/local-dev-guide.md.
"""
import os
import subprocess
import sys


def main() -> int:
    ndk_root = os.environ.get("ANDROID_NDK_ROOT") or os.path.join(
        os.environ.get("LOCALAPPDATA", ""),
        r"Android\Sdk\ndk\27.0.12077973",
    )
    lld = os.path.join(ndk_root, r"toolchains\llvm\prebuilt\windows-x86_64\bin\ld.lld.exe")
    selflib = os.path.join(
        os.environ.get("USERPROFILE", ""),
        r".rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\lib\self-contained",
    )
    if not os.path.exists(lld):
        sys.stderr.write(f"warkam-ld-lld: ld.lld.exe not found at {lld}\n")
        return 1

    args = sys.argv[1:]
    expanded = []
    for a in args:
        if a.startswith("@") and os.path.exists(a[1:]):
            with open(a[1:], "r", encoding="utf-8", errors="ignore") as f:
                expanded.append(f.read())
        else:
            expanded.append(a)
    joined = " ".join(expanded)
    is_dll = ("-shared" in joined) or ("--dll" in joined)

    cmd = [lld]
    if args[:2] == ["-flavor", "gnu"]:
        cmd += args[:2]
        rest = args[2:]
    else:
        rest = args

    cmd += [f"-L{selflib}"]
    if is_dll:
        cmd += [os.path.join(selflib, "dllcrt2.o"), "-e", "DllMainCRTStartup"]
    else:
        cmd += [os.path.join(selflib, "crt2.o"), "-e", "mainCRTStartup"]
    cmd += rest
    return subprocess.call(cmd)


if __name__ == "__main__":
    raise SystemExit(main())

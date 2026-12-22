#!/usr/bin/env python3
"""Strict dependency-free structural validator for WARKAM GitHub Actions workflows & templates."""
import glob
import pathlib
import re
import sys

SHA_RE = re.compile(r"uses:\s+[^@\s]+@([0-9a-f]{40})\b")


def validate_workflows() -> int:
    errors = []
    workflows = sorted(glob.glob(".github/workflows/*.yml"))
    if not workflows:
        errors.append("No workflow files found under .github/workflows/")
    for path in workflows:
        text = pathlib.Path(path).read_text(encoding="utf-8")
        lines = text.splitlines()
        if "\t" in text:
            errors.append(f"{path}: contains tab characters")
        for key in ("name:", "on:", "permissions:", "concurrency:", "jobs:"):
            if not any(line.startswith(key) for line in lines):
                errors.append(f"{path}: missing top-level '{key}'")
        if "contents: read" not in text:
            errors.append(f"{path}: missing least-privilege 'contents: read'")
        for lineno, line in enumerate(lines, 1):
            stripped = line.strip()
            if stripped.startswith("uses:") or stripped.startswith("- uses:"):
                if not SHA_RE.search(stripped):
                    errors.append(f"{path}:{lineno}: action not pinned to 40-char commit SHA: {stripped}")
        if "actions/upload-artifact@" in text and "retention-days: 7" not in text:
            errors.append(f"{path}: upload-artifact missing 'retention-days: 7'")
    for path in sorted(glob.glob(".github/ISSUE_TEMPLATE/*.yml")) + [".github/dependabot.yml"]:
        text = pathlib.Path(path).read_text(encoding="utf-8")
        if "\t" in text or not text.strip():
            errors.append(f"{path}: empty or contains tabs")
    if errors:
        for e in errors:
            print(f"ERROR: {e}", file=sys.stderr)
        return 1
    print(f"VALIDATED {len(workflows)} workflow(s), issue templates, and dependabot.yml (all actions pinned to 40-char SHA, least-privilege read permissions).")
    return 0


if __name__ == "__main__":
    raise SystemExit(validate_workflows())

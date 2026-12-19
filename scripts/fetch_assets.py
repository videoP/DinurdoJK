#!/usr/bin/env python3
"""Fetch assets/dinurdo-assets.pk4 from the rolling `assets-latest` GitHub release (release immutability must be off, so the file can be overwritten).

The pack is not tracked in git (GitHub rejects files over 100 MB); the commit pins it through
assets/dinurdo-assets.pk4.sha256, written by scripts/publish-assets.ps1. Needs the `gh` CLI and GH_TOKEN/gh auth.
"""
import hashlib
import subprocess
import sys
from pathlib import Path

PACK = Path("assets/dinurdo-assets.pk4")
PIN = Path("assets/dinurdo-assets.pk4.sha256")


def sha256(path):
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def main():
    want = PIN.read_text().split()[0].lower()
    if PACK.is_file() and sha256(PACK) == want:
        print(f"{PACK} already matches the pinned hash")
        return
    subprocess.check_call(["gh", "release", "download", "assets-latest", "--pattern", PACK.name,
                           "--dir", str(PACK.parent), "--clobber"])
    got = sha256(PACK)
    if got != want:
        sys.exit(f"{PACK} sha256 {got} does not match pinned {want}; run scripts/publish-assets.ps1 and commit the new pin")
    print(f"{PACK} verified ({PACK.stat().st_size} bytes)")


if __name__ == "__main__":
    main()

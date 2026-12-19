#!/usr/bin/env python3
"""Merge one pk4 into another: entries from SOURCE are added to TARGET, replacing same-named entries.

    python scripts/pk4_merge.py assets/dinurdo-assets.pk4 dinurdo-corals.pk4

TARGET is rewritten through a temporary file beside it and swapped in only after every entry's CRC checks out.
"""
import os
import sys
import zipfile


def merge(target, source):
    tmp = target + ".merge.tmp"
    with zipfile.ZipFile(target) as t, zipfile.ZipFile(source) as s, zipfile.ZipFile(tmp, "w") as out:
        replaced = {i.filename.lower() for i in s.infolist()}
        for src, skip in ((t, replaced), (s, set())):
            for info in src.infolist():
                if info.filename.lower() in skip:
                    continue
                out.writestr(info, src.read(info), info.compress_type)
    with zipfile.ZipFile(tmp) as z:
        bad = z.testzip()
        if bad:
            os.remove(tmp)
            raise SystemExit(f"CRC failure in merged entry {bad}; {target} untouched")
        count = len(z.namelist())
    os.replace(tmp, target)
    print(f"{target}: {count} entries")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    merge(sys.argv[1], sys.argv[2])

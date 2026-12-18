#!/usr/bin/env python3
"""Regenerate the app pages, the API files and the list pages from docs/catalog.json.gz.

No crawling, no network, no APK work: it reads the published catalog and runs the
same page generator the crawler runs at the end of a cycle, so a template change
reaches the pages in minutes instead of waiting for a crawl.
"""
import gzip
import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "crawler"))


def main():
    import pages

    out = os.path.join(ROOT, "docs")
    with gzip.open(os.path.join(out, "catalog.json.gz"), "rb") as f:
        cat = json.loads(f.read())
    apps = cat.get("apps") or []

    def icon_file(aid):
        return re.sub(r"[^A-Za-z0-9._-]", "_", aid) + ".webp"

    wrote, total = pages.generate(apps, out, icon_file, None)
    print("pages: wrote %d files for %d pages (catalog apps %d, rev %s)"
          % (wrote, total, len(apps), cat.get("rev")))
    return 0


if __name__ == "__main__":
    sys.exit(main())

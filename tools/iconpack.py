#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""kanz icon pack: one self-hosted icon for every row the app shows.

Why this exists
---------------
The app draws a letter tile first, then fetches the real icon per row over the
network. Half the rows the app shows come from the bundled F-Droid list, and
those icons live on f-droid.org / apt.izzysoft.de / f-droid.org/archive, so the
phone waits on a third-party host for those rows. This script fetches each
app's own published icon once, shrinks it to a 96px webp and writes it under
docs/ic/, where the app reads it from the store's own host.

Where the list comes from
-------------------------
The list of rows is read straight out of the published APK (assets/catalog.tsv),
so it always matches what the phone actually displays - including rows that
were added to the app after this script was written.

Rules
-----
* add-only: a file that already exists is left alone (unless --force)
* never writes a letter tile: a row whose icon cannot be fetched stays missing,
  and the app falls back to the source's own URL for it
* no state.json, no data/ writes: this script owns docs/ic/ and nothing else

Usage
-----
  python tools/iconpack.py                     # fill everything that is missing
  python tools/iconpack.py --limit 50          # try only 50 (testing)
  python tools/iconpack.py --minutes 20        # soft time cap
  python tools/iconpack.py --workers 8
  python tools/iconpack.py --tsv path/to/catalog.tsv   # use a local list
"""

import argparse
import concurrent.futures
import io
import json
import os
import re
import sys
import time
import urllib.request
import zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "docs", "ic")
APK = os.path.join(ROOT, "docs", "kanz.apk")
APK_URL = "https://ibra8y3-web.github.io/kanz/kanz.apk"
UA = "Kanz-Iconpack/1.0 (+https://ibra8y3-web.github.io/kanz/)"

# same order as BASES in the app
BASES = [
    "https://f-droid.org/repo/",
    "https://apt.izzysoft.de/fdroid/repo/",
    "https://f-droid.org/archive/",
    "https://guardianproject.info/fdroid/repo/",
    "https://calyxos.gitlab.io/calyx-fdroid-repo/fdroid/repo/",
    "https://repo.microg.org/fdroid/repo/",
    "https://molly.im/fdroid/foss/fdroid/repo/",
    "https://mobileapp.bitwarden.com/fdroid/repo/",
    "https://cdn.kde.org/android/stable-releases/fdroid/repo/",
    "https://cdn.kde.org/android/nightly/fdroid/repo/",
]

try:
    from PIL import Image
except Exception:  # pillow is installed by the workflow
    Image = None


def log(*a):
    print(*a, flush=True)


def name_for(pk):
    return "fd_" + re.sub(r"[^A-Za-z0-9._-]", "_", pk) + ".webp"


def read_rows(args):
    """returns [(package, icon_path, repo_index)] for every row the app shows"""
    raw = None
    if args.tsv and os.path.exists(args.tsv):
        with open(args.tsv, encoding="utf-8") as f:
            raw = f.read()
        log("list:", args.tsv)
    elif os.path.exists(APK):
        with zipfile.ZipFile(APK) as z:
            raw = z.read("assets/catalog.tsv").decode("utf-8", "ignore")
        log("list:", APK, "(assets/catalog.tsv)")
    else:
        log("no local APK, downloading", APK_URL)
        req = urllib.request.Request(APK_URL, headers={"User-Agent": UA})
        blob = urllib.request.urlopen(req, timeout=120).read()
        with zipfile.ZipFile(io.BytesIO(blob)) as z:
            raw = z.read("assets/catalog.tsv").decode("utf-8", "ignore")
        log("list: downloaded APK,", len(blob), "bytes")

    rows = []
    for ln in raw.splitlines():
        f = ln.split("\t")
        if len(f) < 21:
            continue
        pk, icon = f[0], f[13].strip()
        if not pk or not icon:
            continue          # empty icon = the app already uses icons/fd_<pk>.webp
        try:
            repo = int(f[19])
        except ValueError:
            repo = 0
        rows.append((pk, icon, repo))
    return rows


def fetch(url, tries=2):
    for i in range(tries):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": UA})
            r = urllib.request.urlopen(req, timeout=25)
            if r.status != 200:
                return None
            data = r.read(4 * 1024 * 1024 + 1)
            if not data or len(data) > 4 * 1024 * 1024:
                return None
            return data
        except Exception:
            if i + 1 < tries:
                time.sleep(1)
    return None


def to_icon(raw):
    """bytes -> 96x96 RGBA image, or None when the image is unusable"""
    try:
        im = Image.open(io.BytesIO(raw))
        im.load()
        im = im.convert("RGBA")
    except Exception:
        return None
    if min(im.size) < 24:
        return None
    im.thumbnail((96, 96), Image.LANCZOS)
    sq = Image.new("RGBA", (96, 96), (0, 0, 0, 0))
    sq.paste(im, ((96 - im.size[0]) // 2, (96 - im.size[1]) // 2))
    if sq.getchannel("A").getextrema()[1] < 40:      # fully transparent
        return None
    px = [q for q in sq.getdata() if q[3] > 40]
    if px and sum(1 for q in px if min(q[:3]) > 235) / len(px) > 0.8:
        bg = Image.new("RGBA", (96, 96), (30, 27, 75, 255))   # white glyph -> dark tile
        bg.alpha_composite(sq)
        sq = bg
    return sq


def build_one(job):
    pk, icon, repo = job
    dest = os.path.join(OUT, name_for(pk))
    base = BASES[repo] if 0 <= repo < len(BASES) else BASES[0]
    url = base + icon.lstrip("/")
    raw = fetch(url)
    if raw is None:
        return (pk, "fetch-fail", 0)
    im = to_icon(raw)
    if im is None:
        return (pk, "bad-image", 0)
    buf = io.BytesIO()
    im.save(buf, "WEBP", quality=82, method=6)
    data = buf.getvalue()
    tmp = dest + ".part"
    with open(tmp, "wb") as f:
        f.write(data)
    os.replace(tmp, dest)
    return (pk, "ok", len(data))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--limit", type=int, default=0, help="0 = every row")
    ap.add_argument("--minutes", type=float, default=0, help="soft time cap, 0 = none")
    ap.add_argument("--workers", type=int, default=8)
    ap.add_argument("--force", action="store_true", help="rebuild icons that already exist")
    ap.add_argument("--tsv", default="")
    args = ap.parse_args()

    if Image is None:
        log("PIL missing: pip install pillow")
        return 2

    os.makedirs(OUT, exist_ok=True)
    rows = read_rows(args)
    if not rows:
        log("no rows found")
        return 2

    have = 0
    todo = []
    for job in rows:
        dest = os.path.join(OUT, name_for(job[0]))
        if os.path.exists(dest) and os.path.getsize(dest) > 100 and not args.force:
            have += 1
        else:
            todo.append(job)
    if args.limit:
        todo = todo[: args.limit]

    log("rows the app shows:", len(rows), "| already self-hosted:", have, "| to fetch now:", len(todo))
    if not todo:
        write_manifest(rows, have, [], args)
        return 0

    deadline = time.time() + args.minutes * 60 if args.minutes else None
    ok = fail = bad = 0
    failed = []
    total_bytes = 0
    t0 = time.time()
    with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, args.workers)) as ex:
        futures = {ex.submit(build_one, job): job for job in todo}
        done = 0
        for fut in concurrent.futures.as_completed(futures):
            done += 1
            try:
                pk, status, nbytes = fut.result()
            except Exception as e:
                pk, status, nbytes = futures[fut][0], "error:%s" % type(e).__name__, 0
            if status == "ok":
                ok += 1
                total_bytes += nbytes
            elif status == "bad-image":
                bad += 1
                failed.append(pk)
            else:
                fail += 1
                failed.append(pk)
            if done % 200 == 0:
                log("  %d/%d  ok=%d fail=%d  %.1f min" % (done, len(todo), ok, fail + bad, (time.time() - t0) / 60))
            if deadline and time.time() > deadline:
                for f2 in futures:
                    f2.cancel()
                log("time cap reached, stopping")
                break

    log("fetched %d icons (%.1f MB), failed %d, unusable image %d, %.1f min" %
        (ok, total_bytes / 1e6, fail, bad, (time.time() - t0) / 60))
    write_manifest(rows, have + ok, failed, args)
    return 0


def write_manifest(rows, present, failed, args):
    man = {
        "built": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "rows": len(rows),
        "icons_present": present,
        "missing": max(0, len(rows) - present),
        "failed_sample": failed[:300],
    }
    with open(os.path.join(OUT, "manifest.json"), "w", encoding="utf-8") as f:
        json.dump(man, f, ensure_ascii=False, indent=1)
    log("manifest:", json.dumps(man, ensure_ascii=False)[:400])


if __name__ == "__main__":
    sys.exit(main())

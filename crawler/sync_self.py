"""Put the store's own newest release into the published catalog at publish time.

Why this exists: the catalog (docs/catalog.json.gz) is the only place the app reads
a version list from, and it is written by the crawler at the end of a full cycle.
A release published between two cycles therefore stays invisible in the app's
«سجل النسخ» until the next cycle publishes — up to half a day, and longer while a
cycle is still running. This script closes that gap: it takes the version that
docs/app.json already states (the same file the in-app self-update reads) and puts
it at the top of the store's own entries, then republishes the catalog files the
way crawl.publish() does (rev + 1, delta over the last delta_window_revs revisions,
meta rewritten to match), so a client picks the change up through the normal delta.

Run it after every release (the self-sync workflow does that on `release: published`
and on any push that changes docs/app.json). It is idempotent: when the catalog
already carries the version, it changes nothing and exits 0.

Nothing here deletes a version: history is only ever appended to.
"""
import gzip
import json
import os
import re
import sys
import time

# the store's own repos, as they appear in the catalog (both the crawled entries and
# the self entry that self_entry() writes under the kanz-catalog id)
SELF_IDS = ("ibra8y3-web/kanz", "ibra8y3-web/kanz-app", "ibra8y3-web/kanz-catalog")


def vkey(v):
    """Same ordering key crawl.vkey uses, so the list is sorted exactly as a crawl sorts it."""
    tag = (v.get("tag") or v[0] or "").strip().lower() if isinstance(v, dict) else (v[0] or "").strip().lower()
    if len(tag) > 1 and tag[0] == "v" and tag[1].isdigit():
        tag = tag[1:]
    out = []
    for part in re.split(r"[.\-_+~ ]+", tag):
        if not part:
            continue
        m = re.match(r"^(\d+)", part)
        out.append((0, int(m.group(1)), part[m.end():]) if m else (1, 0, part))
    return out


def read_gz(path):
    with gzip.open(path, "rt", encoding="utf-8") as f:
        return json.load(f)


def write_gz(path, obj):
    b = json.dumps(obj, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    with gzip.GzipFile(path, "wb", compresslevel=9, mtime=0) as f:
        f.write(b)
    return len(b)


def load_cfg(root):
    p = os.path.join(root, "config.json")
    cfg = {}
    if os.path.exists(p):
        try:
            cfg = json.load(open(p, encoding="utf-8"))
        except Exception:
            cfg = {}
    return cfg


def retag(url, tag):
    """Keep each entry's own download URL shape and only swap the release tag in it."""
    if "/releases/download/" in url:
        return re.sub(r"/releases/download/[^/]+/", "/releases/download/%s/" % tag, url, count=1)
    return url


def sync(root=".", today=None):
    docs = os.path.join(root, "docs")
    app_json = os.path.join(docs, "app.json")
    cat_path = os.path.join(docs, "catalog.json.gz")
    delta_path = os.path.join(docs, "delta.json.gz")
    meta_path = os.path.join(docs, "meta.json")
    for p in (app_json, cat_path, meta_path):
        if not os.path.exists(p):
            return {"ok": False, "reason": "missing %s" % p}

    appj = json.load(open(app_json, encoding="utf-8"))
    m = re.match(r"[\d.]+", appj.get("version", ""))
    if not m:
        return {"ok": False, "reason": "app.json has no version"}
    ver = m.group(0)
    tag = "v" + ver
    size = int(appj.get("size") or 0)
    sha = appj.get("sha256", "")
    if not size or not sha:
        apk = os.path.join(docs, appj.get("file", "kanz.apk"))
        if os.path.exists(apk):
            import hashlib
            b = open(apk, "rb").read()
            size = size or len(b)
            sha = sha or hashlib.sha256(b).hexdigest()
    if not size or not sha:
        return {"ok": False, "reason": "app.json has no size/sha256 and the apk is not here"}

    date = today or time.strftime("%Y-%m-%d", time.gmtime())
    cat = read_gz(cat_path)
    cfg = load_cfg(root)
    window = int(cfg.get("delta_window_revs", 40))

    rev = int(cat.get("rev", 0)) + 1
    gen = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    touched = []
    for a in cat["apps"]:
        if a.get("id") not in SELF_IDS:
            continue
        vs = a.get("v") or []
        if any(v[0] == tag for v in vs):
            continue
        base_url = vs[0][5] if vs else ""
        url = retag(base_url, tag)
        # [tag, date, file, size, sha256, url, source, prerelease, gone, superseded]
        vs.append([tag, date, appj.get("file", "kanz.apk"), size, sha, url, "api", 0, 0, 0])
        vs.sort(key=lambda v: ((v[1] or ""), vkey(v)), reverse=True)
        a["v"] = vs
        a["r"] = rev
        touched.append(a.get("id"))

    if not touched:
        return {"ok": True, "changed": False, "version": ver, "rev": cat.get("rev")}

    cat["rev"] = rev
    cat["gen"] = gen
    base = max(0, rev - window)
    delta = {"fmt": 1, "rev": rev, "base": base, "gen": gen,
             "apps": [x for x in cat["apps"] if x.get("r", 0) >= base]}
    write_gz(cat_path, cat)
    write_gz(delta_path, delta)

    meta = json.load(open(meta_path, encoding="utf-8"))
    meta.update({"rev": rev, "gen": gen, "count": len(cat["apps"]),
                 "full_bytes": os.path.getsize(cat_path), "delta_bytes": os.path.getsize(delta_path),
                 "delta_base": base, "versions": sum(len(x.get("v") or []) for x in cat["apps"])})
    with open(meta_path, "w", encoding="utf-8") as f:
        json.dump(meta, f, ensure_ascii=False, indent=1)
        f.write("\n")
    return {"ok": True, "changed": True, "version": ver, "rev": rev, "entries": touched,
            "full_bytes": meta["full_bytes"], "delta_bytes": meta["delta_bytes"], "delta_base": base}


if __name__ == "__main__":
    root = sys.argv[1] if len(sys.argv) > 1 else "."
    print(json.dumps(sync(root), ensure_ascii=False))

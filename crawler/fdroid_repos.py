"""Third-party F-Droid repositories as catalog sources.

Add-only. This module never edits, renames or removes an entry that is already in the catalog: it
only appends apps that are not there yet. Four rules keep one app from appearing twice:

  * the app id is "fdroid:<package>", the same id an F-Droid submission gets, so the catalog key
    itself guarantees one entry per package and an entry that is already there always wins
    (official F-Droid first, because submissions are processed before this module runs);
  * a candidate whose source repo is already in the catalog is skipped, so an app that is listed
    from its GitHub/GitLab/Codeberg repo is not listed again because a repo also ships it;
  * a candidate whose APK sha256 is already used by any entry is skipped, so the same build can
    never be listed twice from two different sources;
  * when two of the new repos carry the same package, the one with the newest version wins (ties
    keep the earlier repo in config order).

Everything else follows the crawler's existing rules: only licenses in config licenses_ok (with a
small alias map for the spellings F-Droid repos actually use, mapped onto the same SPDX ids - no
license is added to the allowed set), the same deny regex, the same apk_ok() file filter, and only
versions that carry a sha256.
"""

import json
import os
import re
import time
import urllib.parse
import urllib.request

UA = "kanz-catalog-crawler/1.0 (+https://github.com)"
INDEX_NAMES = ("index-v2.json", "index-v1.json")

# spellings that appear in real F-Droid indexes, mapped onto the SPDX id that licenses_ok already
# lists. This does not widen the allowed set: an alias only counts if its target is already allowed.
LIC_ALIAS = {
    "gpl-3.0+": "GPL-3.0-or-later",
    "gpl-2.0+": "GPL-2.0-or-later",
    "gplv3": "GPL-3.0",
    "gplv2": "GPL-2.0",
    "gpl-3": "GPL-3.0",
    "gpl-2": "GPL-2.0",
    "lgpl-3.0+": "LGPL-3.0",
    "lgpl-2.1+": "LGPL-2.1",
    "agpl-3.0+": "AGPL-3.0-or-later",
    "apache2": "Apache-2.0",
    "apache-2": "Apache-2.0",
    "apache 2.0": "Apache-2.0",
    "bsd": "BSD-3-Clause",
    "mit/x11": "MIT",
}


def _get(url, timeout=60):
    r = urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": UA}), timeout=timeout)
    return r.read()


def _ms_date(ms):
    try:
        return time.strftime("%Y-%m-%d", time.gmtime((ms or 0) / 1000))
    except Exception:
        return ""


def _v2_versions(entry, base):
    out = []
    for vc, v in (entry.get("versions") or {}).items():
        f = v.get("file") or {}
        name = f.get("name") or ""
        sha = (f.get("sha256") or "").lower()
        if not name or not sha:
            continue
        man = v.get("manifest") or {}
        out.append({"tag": str(man.get("versionName") or vc), "date": _ms_date(v.get("added")),
                    "file": name, "size": int(f.get("size") or 0), "sha": sha,
                    "url": base + "apk/" + urllib.parse.quote(name), "hs": "api", "pre": 0})
    return out


def _v1_versions(entry, base):
    out = []
    for v in entry or []:
        name = v.get("apkName") or ""
        sha = (v.get("hash") or "").lower() if (v.get("hashType") or "").lower() == "sha256" else ""
        if not name or not sha:
            continue
        out.append({"tag": str(v.get("versionName") or v.get("versionCode") or "?"), "date": _ms_date(v.get("added")),
                    "file": name, "size": int(v.get("size") or 0), "sha": sha,
                    "url": base + urllib.parse.quote(name), "hs": "api", "pre": 0})
    return out


def _en(x):
    return (x or {}).get("en-US") if isinstance(x, dict) else x


def _v2_meta(entry):
    m = entry.get("metadata") or {}
    icon = ((m.get("icon") or {}).get("en-US") or {}).get("name") or ""
    return {"name": _en(m.get("name")), "summary": _en(m.get("summary")),
            "license": m.get("license") or "", "icon": icon, "src": m.get("sourceCode") or ""}


def parse_index(doc, which, base):
    """returns {package: {name, summary, license, icon, src, versions[]}} for one repo index"""
    apps = {}
    if which == "index-v2.json":
        for pkg, entry in (doc.get("packages") or {}).items():
            m = _v2_meta(entry)
            vs = _v2_versions(entry, base)
            if not vs:
                continue
            apps[pkg] = {"name": m["name"] or pkg, "summary": m["summary"] or "", "license": m["license"],
                         "icon": (base + m["icon"]) if m["icon"] else "", "src": m["src"], "versions": vs}
    else:
        meta = {}
        for a in doc.get("apps") or []:
            pkg = a.get("packageName")
            if pkg:
                meta[pkg] = a
        for pkg, entry in (doc.get("packages") or {}).items():
            vs = _v1_versions(entry, base)
            if not vs:
                continue
            m = meta.get(pkg) or {}
            ic = m.get("icon") or ""
            apps[pkg] = {"name": m.get("name") or pkg, "summary": m.get("summary") or "", "license": m.get("license") or "",
                         "icon": (base + ic) if ic else "", "src": m.get("sourceCode") or "", "versions": vs}
    return apps


def load_index(base, log):
    """(apps, which_index, error) - error is '' when the index served"""
    b = base.rstrip("/") + "/"
    err = ""
    for name in INDEX_NAMES:
        try:
            raw = _get(b + name)
        except Exception as e:
            err = "%s: %s" % (name, repr(e)[:70])
            continue
        try:
            doc = json.loads(raw.decode("utf-8"))
        except Exception as e:
            err = "%s: bad json %s" % (name, repr(e)[:50])
            continue
        apps = parse_index(doc, name, b)
        if apps:
            return apps, name, ""
        err = name + ": no package with a sha256 version"
    return {}, "-", err or "unreachable"


def norm_src(url):
    """github.com/owner/repo style key for a source-code url or a catalog id"""
    s = (url or "").strip().lower()
    s = re.sub(r"^https?://", "", s)
    s = re.sub(r"^www\.", "", s)
    s = s.split("#")[0].split("?")[0].rstrip("/")
    if s.endswith(".git"):
        s = s[:-4]
    m = re.match(r"^(github\.com|gitlab\.com|codeberg\.org)/([^/]+)/([^/]+)", s)
    return "%s/%s/%s" % (m.group(1), m.group(2), m.group(3)) if m else ""


SRC_PREFIXES = ("android_packages_apps_", "android_package_apps_", "android_app_", "android_")
SRC_SUFFIXES = ("-android", "_android", "-app", "-apps", "-mobile", "-client")


def src_key(url):
    """(owner, repo) identity that ignores the usual AOSP-style prefixes and platform suffixes,
    so microg/GmsCore and microg/android_packages_apps_GmsCore count as the same source repo"""
    k = norm_src(url)
    if not k:
        return None
    _, owner, repo = k.split("/", 2)
    r = repo
    for pre in SRC_PREFIXES:
        if r.startswith(pre):
            r = r[len(pre):]
            break
    for suf in SRC_SUFFIXES:
        if r.endswith(suf) and len(r) > len(suf) + 2:
            r = r[:-len(suf)]
            break
    return (owner, r)


def license_id(raw):
    """first license token, alias-mapped onto an SPDX id; '' when it is a compound or unknown spelling"""
    s = (raw or "").strip()
    if not s:
        return ""
    s = re.split(r"\s+and\s+|\s+or\s+|,", s)[0].strip()
    s = re.sub(r"-(only|or-later)$", "", s) if s not in LIC_ALIAS else s
    key = s.lower()
    if key in LIC_ALIAS:
        return LIC_ALIAS[key]
    if re.search(r"\s+and\s+|\s+or\s+", raw, re.I):
        return ""          # compound expression: not judged here, so it is skipped
    return s


def _square(raw, size=128):
    try:
        import io
        from PIL import Image
        im = Image.open(io.BytesIO(raw)).convert("RGBA")
        w, h = im.size
        if min(w, h) < 24:
            return None
        m = min(w, h)
        l = (w - m) // 2
        t = 0 if h > w * 1.3 else (h - m) // 2
        im = im.crop((l, t, l + m, t + m)).resize((size, size), Image.LANCZOS)
        bg = Image.new("RGBA", (size, size), (255, 255, 255, 255))
        bg.alpha_composite(im)
        return bg.convert("RGB")
    except Exception:
        return None


def _store_icon(url, path):
    try:
        raw = _get(url, 30)
        if not raw or len(raw) > 3 * 1024 * 1024:
            return False
        im = _square(raw)
        if im is None:
            return False
        os.makedirs(os.path.dirname(path), exist_ok=True)
        im.save(path, "WEBP", quality=75, method=6)
        return True
    except Exception:
        return False


def run(S, CFG, h, dry=False):
    """append new apps from CFG['fdroid_repos']. h carries the crawler's own helpers so the rules stay one copy."""
    repos = [r for r in (CFG.get("fdroid_repos") or []) if r]
    if not repos:
        return {"repos": 0}
    log = h["log"]
    now = h["now"]
    budget = time.time() + CFG.get("fdroid_repo_minutes", 6) * 60
    icon_budget = CFG.get("fdroid_icons_per_run", 40)

    seen_sha = set()
    known_src = set()
    for aid, a in S["apps"].items():
        for v in a.get("versions") or []:
            if v.get("sha"):
                seen_sha.add(v["sha"])
        if aid.startswith("fdroid:"):
            continue          # our own appends are covered by the package id, and their siblings stay addable
        for u in (aid, a.get("url") or ""):
            k = norm_src(u)
            if k:
                known_src.add(k)
            sk = src_key(u)
            if sk:
                known_src.add("%s/%s" % sk)
    known_pkg = set(i[7:] for i in S["apps"] if i.startswith("fdroid:"))

    # pass 1: read every live index and keep, per package, the repo with the newest version
    chosen = {}
    per_repo = []
    for base in repos:
        if time.time() > budget:
            log("fdroid repos: time budget done before", base)
            per_repo.append({"repo": base, "state": "skipped (time budget)", "seen": 0})
            continue
        apps, which, err = load_index(base, log)
        if err:
            per_repo.append({"repo": base, "state": "dead: " + err, "seen": 0})
            log("fdroid repo dead:", base, err)
            continue
        lost = 0
        for pkg, c in apps.items():
            newest = max((v.get("date") or "") for v in c["versions"])
            cur = chosen.get(pkg)
            if cur is not None and newest <= cur["newest"]:
                lost += 1
                continue
            chosen[pkg] = {"pkg": pkg, "repo": base, "index": which, "newest": newest, "c": c}
        per_repo.append({"repo": base, "state": "ok (%s)" % which, "seen": len(apps), "lost_older": lost})

    # pass 2: the crawler's own rules, then append
    counts = {}
    details = []
    for item in chosen.values():
        pkg, base, c = item["pkg"], item["repo"], item["c"]
        st = counts.setdefault(base, {"won": 0, "added": 0, "dup": 0, "lic": 0, "bad": 0})
        st["won"] += 1
        aid = "fdroid:" + pkg
        if pkg in known_pkg or aid in S["apps"]:
            st["dup"] += 1
            details.append({"pkg": pkg, "repo": base, "decision": "dup", "why": "package already in the catalog"})
            continue
        src = norm_src(c.get("src"))
        sk = src_key(c.get("src"))
        if src and (src in known_src or (sk and ("%s/%s" % sk) in known_src)):
            st["dup"] += 1
            details.append({"pkg": pkg, "repo": base, "decision": "dup", "why": "source repo already listed: " + src})
            continue
        spdx = license_id(c["license"])
        ok, licv = h["license_verdict"](spdx, "f-droid") if spdx else (False, "license:none")
        if not ok:
            st["lic"] += 1
            details.append({"pkg": pkg, "repo": base, "decision": "license", "why": "%r -> %s" % (c["license"], licv)})
            continue
        if h["deny"].search(c["name"] + " " + (c["summary"] or "")):
            st["bad"] += 1
            details.append({"pkg": pkg, "repo": base, "decision": "other", "why": "deny keywords"})
            continue
        vs = [v for v in c["versions"] if h["apk_ok"](v["file"], v["size"]) and v["sha"] not in seen_sha]
        if not vs:
            st["bad"] += 1
            details.append({"pkg": pkg, "repo": base, "decision": "other", "why": "no version left after the apk/sha filter"})
            continue
        vs.sort(key=lambda v: ((v.get("date") or ""), h["vkey"](v)), reverse=True)
        meta = {"id": aid, "owner": "f-droid", "name": (c["name"] or pkg)[:80],
                "desc": re.sub(r"<[^>]+>", "", c["summary"] or "")[:200],
                "topics": [], "spdx": spdx, "archived": False, "fork": False, "stars": 0,
                "url": base, "host": "fdroid", "pushed": "", "avatar": c["icon"]}
        a = h["new_app"](meta, licv)
        a["checked"] = now()
        a["pkg"] = pkg
        a["repo"] = base
        if c.get("src"):
            a["src"] = c["src"]
        if icon_budget > 0 and c["icon"] and not dry:
            if _store_icon(c["icon"], os.path.join(h["icons_dir"], h["icon_file"](aid))):
                a["ic"] = 1
                icon_budget -= 1
                st["icons"] = st.get("icons", 0) + 1
        S["apps"][aid] = a
        h["merge_versions"](a, vs, now())
        a["r"] = S["rev"] + 1
        known_pkg.add(pkg)
        for v in vs:
            seen_sha.add(v["sha"])
        st["added"] += 1
        details.append({"pkg": pkg, "repo": base, "decision": "added", "why": "%d versions, %s" % (len(vs), licv)})
        log("FDREPO NEW", base, pkg, len(vs), "versions")

    report = {"repos": len([p for p in per_repo if p["state"].startswith("ok")]), "packages": len(chosen),
              "added": sum(v.get("added", 0) for v in counts.values()), "per_repo": [], "details": details}
    for p in per_repo:
        row = dict(p)
        row.update(counts.get(p["repo"], {}))
        report["per_repo"].append(row)
        log("fdroid repo %s %s: seen %s added %s dup %s license %s other-skip %s" % (
            p["repo"], p["state"], p.get("seen", 0), row.get("added", 0), row.get("dup", 0), row.get("lic", 0), row.get("bad", 0)))
    log("fdroid repos total:", json.dumps({k: v for k, v in report.items() if k not in ("per_repo", "details")}, ensure_ascii=False))
    return report

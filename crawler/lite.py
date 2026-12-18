"""Kanz Lite: one patch per app update (previous release -> newest release), built for free on
GitHub Actions and published with the catalog at docs/p/.

The phone asks for  p/<slug>-<newsha12>-<oldsha12>.patch ; a 404 just means: download the whole
file like before. Patch.java makes and applies the same format.
"""
import os
import re
import subprocess
import tempfile
import time
import urllib.request

UA = "kanz-catalog-crawler/1.0 (+https://github.com)"
_JAR = [None]


def slug(aid):
    return re.sub(r"[^A-Za-z0-9._-]", "_", aid)


def _get(url, path, max_bytes):
    n = 0
    try:
        r = urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": UA}), timeout=180)
        with open(path, "wb") as f:
            while True:
                b = r.read(1 << 20)
                if not b:
                    break
                n += len(b)
                if n > max_bytes:
                    return 0
                f.write(b)
    except Exception:
        return 0
    return n


def _pick(versions, tag):
    top = [v for v in versions if v["tag"] == tag]
    top.sort(key=lambda v: (0 if re.search(r"arm64|universal|all", v["file"], re.I) else
                            1 if not re.search(r"x86", v["file"], re.I) else 2, -(v.get("size") or 0)))
    return top[0] if top else None


def _tool(root, log):
    """compile Patch.java once per run"""
    if _JAR[0]:
        return _JAR[0]
    out = tempfile.mkdtemp()
    src = os.path.join(root, "crawler", "Patch.java")
    r = subprocess.run(["javac", "-nowarn", "-d", out, src], capture_output=True, text=True)
    if r.returncode != 0:
        log("lite: javac failed", r.stderr[-400:])
        return None
    _JAR[0] = out
    return out


def patch_pass(S, out_dir, log, root, limit=6, mb_per_run=800, minutes=8, max_file_mb=150):
    state = S.setdefault("lite", {})
    pdir = os.path.join(out_dir, "p")
    os.makedirs(pdir, exist_ok=True)
    stop = time.time() + minutes * 60
    budget = mb_per_run * 1024 * 1024
    done = 0
    apps = sorted(S["apps"].values(), key=lambda a: a.get("added", ""), reverse=True)
    for a in apps:
        if done >= limit or budget <= 0 or time.time() > stop:
            break
        vs = [v for v in a["versions"] if not v.get("gone") and not v.get("pre")]
        if len(vs) < 2:
            continue
        new, old = _pick(vs, vs[0]["tag"]), _pick(vs, vs[1]["tag"])
        if not new or not old or new["sha"] == old["sha"]:
            continue
        if state.get(a["id"]) == new["sha"]:
            continue
        if (new.get("size") or 0) > max_file_mb * 1024 * 1024 or (old.get("size") or 0) > max_file_mb * 1024 * 1024:
            continue
        jar = _tool(root, log)
        if not jar:
            return done
        d = tempfile.mkdtemp()
        fa, fb = os.path.join(d, "old.apk"), os.path.join(d, "new.apk")
        got = _get(old["url"], fa, max_file_mb * 1024 * 1024)
        got += _get(new["url"], fb, max_file_mb * 1024 * 1024)
        budget -= got
        if not os.path.exists(fa) or not os.path.exists(fb) or os.path.getsize(fa) == 0 or os.path.getsize(fb) == 0:
            continue
        name = "%s-%s-%s.patch" % (slug(a["id"]), new["sha"][:12], old["sha"][:12])
        out = os.path.join(pdir, name)
        r = subprocess.run(["java", "-cp", jar, "store.almasdar.Patch", "make", fa, fb, out + ".tmp"],
                           capture_output=True, text=True)
        if r.returncode != 0 or not os.path.exists(out + ".tmp"):
            log("lite: patch failed", a["id"], (r.stderr or "")[-300:])
            continue
        size = os.path.getsize(out + ".tmp")
        # a patch is only worth a second code path on the phone when it is small in absolute terms
        # and small next to the APK it produces: at most 8 MB and at most 40% of the new APK
        if size > 8 * 1024 * 1024 or size > (new.get("size") or 0) * 0.40:
            log("lite: patch too big, skipped", a["id"], size, new.get("size"))
            os.remove(out + ".tmp")
            state[a["id"]] = new["sha"]
            continue
        os.replace(out + ".tmp", out)
        state[a["id"]] = new["sha"]
        pre = slug(a["id"]) + "-"
        keep = name
        for f in os.listdir(pdir):
            if f.startswith(pre) and f != keep:
                try:
                    os.remove(os.path.join(pdir, f))
                except Exception:
                    pass
        done += 1
        log("lite: patch", a["id"], size, "bytes for", new.get("size"), "(%.1f%%)" % (100.0 * size / max(1, new.get("size") or 1)))
    log("lite: patches written this run:", done)
    return done

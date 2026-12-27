"""Static site generator: one page per app (live catalog + baked F-Droid-style catalog), browse index, names.json for shared lists,
shared-list page, sitemap.xml. Slug = lowercase id with non-alphanumerics as '-', plus first 6 hex of sha1(id). The Android app computes the same slug."""
import os, re, json, gzip, hashlib, html, urllib.parse, datetime, sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "vendor"))
try:
    import segno
except Exception:
    segno = None

_QC = {}
def qr_matrix(text):
    if segno is None: return None
    if text in _QC: return _QC[text]
    try: m = [[1 if c else 0 for c in r] for r in segno.make(text, error="l", micro=False).matrix]
    except Exception: m = None
    if len(_QC) > 64: _QC.clear()
    _QC[text] = m; return m

def qr_svg(text):
    """Offline QR as a compact inline SVG (pure-python segno, no network). Empty string if unavailable."""
    m = qr_matrix(text)
    if not m: return ""
    b = 2; n = len(m); d = []
    for y, row in enumerate(m):
        x = 0
        while x < n:
            if row[x]:
                x0 = x
                while x < n and row[x]: x += 1
                d.append("M%d %dh%dv1h-%dz" % (x0 + b, y + b, x - x0, x - x0))
            else: x += 1
    w = n + 2 * b
    return '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 %d %d" width="180" height="180" shape-rendering="crispEdges" role="img" aria-label="QR"><rect width="%d" height="%d" fill="#fff"/><path d="%s"/></svg>' % (w, w, w, w, "".join(d))

def qr_png(text):
    """Tiny 1-bit PNG, one pixel per module with a 2-module quiet zone (the app scales it up without smoothing)."""
    import zlib, struct
    m = qr_matrix(text)
    if not m: return None
    b = 2; n = len(m); w = n + 2 * b; raw = bytearray()
    for y in range(w):
        bits = [1] * w if (y < b or y >= n + b) else [1] * b + [0 if v else 1 for v in m[y - b]] + [1] * b
        row = bytearray((w + 7) // 8)
        for i, v in enumerate(bits):
            if v: row[i >> 3] |= 0x80 >> (i & 7)
        raw += b"\x00" + row
    def ch(t, d): c = struct.pack(">I", len(d)) + t + d; return c + struct.pack(">I", zlib.crc32(t + d) & 0xffffffff)
    return b"\x89PNG\r\n\x1a\n" + ch(b"IHDR", struct.pack(">IIBBBBB", w, w, 1, 0, 0, 0, 0)) + ch(b"IDAT", zlib.compress(bytes(raw), 9)) + ch(b"IEND", b"")

_HOSTS = {"io.github", "com.github", "io.gitlab", "com.gitlab", "page.codeberg", "org.codeberg", "me.github", "dev.github"}
_NOGROUP = {"com.android", "com.google", "android", "org.fdroid", "com.example"}
def dev_key(aid):
    """Owner of the repo for GitHub-style ids, otherwise the package namespace. Must match devKey() in the Android app."""
    if "/" in aid: return aid.split("/")[0].lower()
    p = aid.lower().split(".")
    if len(p) >= 4 and ".".join(p[:2]) in _HOSTS: return ".".join(p[:3])
    if len(p) >= 3 and ".".join(p[:2]) not in _NOGROUP and ".".join(p[:2]) not in _HOSTS: return ".".join(p[:2])
    return aid.lower()

def _write_bytes(path, data):
    try:
        if open(path, "rb").read() == data: return 0
    except Exception: pass
    os.makedirs(os.path.dirname(path), exist_ok=True)
    open(path, "wb").write(data); return 1

SITE = "https://ibra8y3-web.github.io/kanz/"   # data host: icons, screenshots, the api files, sitemap
SHARE = "https://kanz-store.pages.dev/"        # the address people see, share and copy
SELF_ID = "ibra8y3-web/kanz-catalog"
HERE = os.path.dirname(os.path.abspath(__file__))
BASES = ["https://f-droid.org/repo/", "https://apt.izzysoft.de/fdroid/repo/", "https://f-droid.org/archive/", "https://guardianproject.info/fdroid/repo/",
         "https://calyxos.gitlab.io/calyx-fdroid-repo/fdroid/repo/", "https://repo.microg.org/fdroid/repo/", "https://molly.im/fdroid/foss/fdroid/repo/",
         "https://mobileapp.bitwarden.com/fdroid/repo/", "https://cdn.kde.org/android/stable-releases/fdroid/repo/", "https://cdn.kde.org/android/nightly/fdroid/repo/"]

def slug(aid):
    s = re.sub(r"[^a-z0-9]+", "-", aid.lower()).strip("-")
    x = hashlib.sha1(aid.encode("utf-8")).hexdigest()[:6]
    return (s + "-" + x) if s else x + "0000"

def _mb(n):
    try: n = int(n)
    except Exception: return ""
    if n <= 0: return ""
    return "%.1f MB" % (n / 1048576.0) if n >= 1048576 else "%d KB" % max(1, n // 1024)

def _best(a):
    vs = a.get("v") or []
    for v in vs:
        if not v[7] and not v[8]: return v
    return vs[0] if vs else None

def live_items(apps, icon_file, out):
    for a in apps:
        if a.get("arch") == 1 or a.get("dup"): continue
        v = _best(a)
        if not v: continue
        ic = (SITE + "icons/" + icon_file(a["id"])) if a.get("ic") == 1 else (SITE + "icon.png")
        nm = a.get("n") or a["id"].split("/")[-1]
        letter = next((ch for ch in nm if ch.isalnum()), "?")
        yield {"id": a["id"], "name": nm, "letter": letter, "desc": (a.get("d") or "").strip(), "ver": v[0], "size": v[3], "sha": v[4],
               "url": v[5], "lic": a.get("l") or "", "icon": ic, "src": a.get("u") or SHARE, "date": (v[1] or "")[:10], "self": a["id"] == SELF_ID,
               "cat": a.get("c") or "", "cats": [a.get("c")] if a.get("c") else [], "live": True, "vers": a.get("v") or [], "stars": a.get("s", 0)}

def baked_items(out):
    f = os.path.join(HERE, "baked.tsv")
    if not os.path.exists(f): return
    # the app's own category list (same order as the indices in baked.tsv); cats.txt is the older short list
    cats = []
    for fn in ("cats_app.txt", "cats.txt"):
        try: cats = [l.strip() for l in open(os.path.join(HERE, fn), encoding="utf-8") if l.strip()]
        except Exception: cats = []
        if cats: break
    for ln in open(f, encoding="utf-8"):
        p = ln.rstrip("\n").split("\t")
        if len(p) < 13: continue
        pk, name, sm, cat, lic, apk, sha, size, vn, upd, icon, repo, desc = p[:13]
        try: ri = int(repo)
        except Exception: ri = 0
        base = BASES[ri] if 0 <= ri < len(BASES) else BASES[0]
        local = os.path.join(out, "icons", "fd_" + re.sub(r"[^A-Za-z0-9._-]", "_", pk) + ".webp")
        ic = (base + icon.lstrip("/")) if icon else ((SITE + "icons/" + os.path.basename(local)) if os.path.exists(local) else (SITE + "icon.png"))
        try: d = datetime.datetime.utcfromtimestamp(int(upd)).strftime("%Y-%m-%d")
        except Exception: d = ""
        # a bundled app can sit in more than one section (the app reads every index in the column);
        # keep them all so the site shows it in the same sections as the app, not only the first
        cns = []
        for _part in cat.split(","):
            try: ci = int(_part.strip())
            except Exception: continue
            if 0 <= ci < len(cats) and cats[ci] not in cns: cns.append(cats[ci])
        cn = cns[0] if cns else ""
        yield {"id": pk, "name": name, "letter": next((ch for ch in name if ch.isalnum()), "?"), "desc": (desc or sm).strip(), "ver": vn, "size": size, "sha": sha, "url": base + apk, "lic": lic, "icon": ic,
               "src": "https://f-droid.org/packages/" + pk + "/" if ri == 0 else SHARE, "date": d, "self": False, "cat": cn, "cats": cns, "live": False, "vers": []}

def fd_feed(items, out):
    """Publish the baked (F-Droid-style) apps the app carries inside its APK, so the site's browse
    list shows the same set and the same total as the app. Additive: the app never reads this file."""
    baked = [n for n in items if not n.get("live")]
    rows = []
    for n in baked:
        v = n.get("vers") or []
        f = v[0][2] if v and len(v[0]) > 2 else ""
        try: size = int(n.get("size") or 0)
        except Exception: size = 0
        rows.append([n["id"], n["name"], (n.get("desc") or "")[:140], n.get("cat") or "", n.get("lic") or "",
                     n.get("ver") or "", (n.get("date") or "")[:10], size, n.get("sha") or "",
                     n.get("url") or "", n.get("icon") or "", f, n.get("src") or "", n.get("cats") or []])
    payload = json.dumps({"fmt": 1, "count": len(rows), "apps": rows}, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    gz = gzip.compress(payload, 9, mtime=0)
    w = _write_bytes(os.path.join(out, "fd.json.gz"), gz)
    live = len([n for n in items if n.get("live")])
    full = 0; rev = 0
    try:
        m = json.load(open(os.path.join(out, "meta.json"), encoding="utf-8"))
        full = int(m.get("full_bytes") or 0); rev = int(m.get("rev") or 0)
    except Exception:
        pass
    # never replace newer totals with older ones: a workflow that rebuilt the pages from an
    # older checkout must not push its stale fdmeta over the cycle that already published
    try:
        _cur = json.load(open(os.path.join(out, "fdmeta.json"), encoding="utf-8"))
        if rev > 0 and int(_cur.get("rev") or 0) > rev:
            return 0
    except Exception:
        pass
    # rev ties these totals to the catalog they were counted from: the site shows the count only while
    # its fdmeta rev matches the catalog rev it serves, so a stale file can never show a wrong number
    meta = {"count": len(rows), "bytes": len(gz), "live": live, "total": live + len(rows), "total_bytes": full + len(gz), "rev": rev}
    w += _write(os.path.join(out, "fdmeta.json"), json.dumps(meta, ensure_ascii=False, separators=(",", ":")))
    return w


CSS = ("body{font-family:system-ui,-apple-system,'Segoe UI',Tahoma,sans-serif;margin:0;background:#f6f6fb;color:#1c1b29}"
       ".w{max-width:640px;margin:0 auto;padding:16px}.top{background:linear-gradient(135deg,#2b1f8f,#7b3fe4);color:#fff;padding:14px 16px}"
       ".top a{color:#fff;text-decoration:none;font-weight:bold}.card{background:#fff;border-radius:16px;padding:16px;margin:14px 0;box-shadow:0 1px 4px #0001}"
       ".h{display:flex;gap:14px;align-items:center}.h img{width:84px;height:84px;border-radius:18px;background:#eee}h1{font-size:22px;margin:0 0 4px}"
       ".s{color:#666;font-size:14px}.g{display:flex;gap:8px;text-align:center}.g div{flex:1;background:#f1effc;border-radius:12px;padding:10px 4px}.g b{display:block}"
       ".b{display:block;text-align:center;padding:14px;border-radius:14px;font-weight:bold;text-decoration:none;margin-top:10px}"
       ".p{background:#5b3fd4;color:#fff}.o{background:#fff;color:#5b3fd4;border:2px solid #5b3fd4}.sh{display:flex;gap:8px;overflow-x:auto}.sh img{height:240px;border-radius:8px;border:1px solid #e6e6f0}.qr{display:flex;justify-content:center;padding:8px}.qr svg{border:1px solid #e6e6f0;border-radius:8px;max-width:100%}.n{font-size:12px;color:#777;margin-top:10px}"
       ".v bdi{white-space:nowrap}.v{display:inline-block;background:#dcfce7;color:#166534;border-radius:20px;padding:5px 12px;font-size:13px;margin-top:12px}"
       "code{font-size:11px;word-break:break-all}ul{padding:0 18px}a.l{color:#5b3fd4}.b small{font-weight:normal;opacity:.85}"
       ".bk a{display:inline-block;margin:4px;padding:8px 14px;background:#f1effc;border-radius:12px;text-decoration:none;color:#5b3fd4}"
       ".h .ai{position:relative;width:84px;height:84px;border-radius:18px;background:#eee;flex:0 0 auto;display:flex;align-items:center;justify-content:center;font:800 34px/1 system-ui;color:#7b3fe4;text-transform:uppercase;overflow:hidden}"
       ".h .ai::before{content:attr(data-i)}.h .ai img{position:absolute;inset:0;width:100%;height:100%;object-fit:cover;background:#eee}"
       ".h>div{min-width:0}h1{overflow-wrap:anywhere}"
       ".g b{min-width:0}.g b bdi{display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:2;overflow:hidden;overflow-wrap:anywhere;line-height:1.35;max-height:2.7em}"
       ".b.sh{display:block;width:100%;box-sizing:border-box;border:0;font:inherit;font-weight:bold;background:#f1effc;color:#5b3fd4;cursor:pointer}"
       ".b.sh.ok{background:#dcfce7;color:#166534}"
       "footer{border-top:1px solid #e2e8f0;padding:18px 0 34px;font-size:13px;color:#64748b}"
       "footer a{color:#64748b;text-decoration:none;border-bottom:1px solid #e2e8f0;margin-inline-end:14px;display:inline-block;margin-bottom:6px}")

SHARE_JS = ('<script>(function(){var b=document.getElementById("shb");if(!b||!b.addEventListener)return;'
    'function ok(){var l=document.getElementById("shl");b.className="b sh ok";l.textContent="تم نسخ الرابط";'
    'setTimeout(function(){b.className="b sh";l.textContent="مشاركة الصفحة";},2500);}'
    'function fb(u){try{var t=document.createElement("textarea");t.value=u;t.setAttribute("readonly","");'
    't.style.position="fixed";t.style.top="-1000px";document.body.appendChild(t);t.select();'
    'document.execCommand("copy");document.body.removeChild(t);ok();}catch(e){}}'
    'b.addEventListener("click",function(){var u=b.getAttribute("data-u"),ti=b.getAttribute("data-t");'
    'if(navigator.share){navigator.share({title:ti,url:u}).catch(function(err){if(err&&err.name==="AbortError")return;fb(u);});return;}'
    'if(navigator.clipboard&&navigator.clipboard.writeText){navigator.clipboard.writeText(u).then(ok,function(){fb(u);});return;}'
    'fb(u);});})();</script>')

def render(n):
    sl = slug(n["id"]); name = n["name"]; desc = n["desc"]; url = SHARE + "a/" + sl + "/"
    e = html.escape
    lic = n["lic"]; known = lic and lic not in ("UNSPECIFIED", "FOSS")
    title = "تحميل %s APK (%s) للأندرويد | كنز" % (name, n["ver"])
    facts = "تحميل %s %s للأندرويد" % (name, n["ver"])
    if _mb(n["size"]): facts += " (%s)" % _mb(n["size"])
    facts += " - مجاني ومفتوح المصدر من متجر كنز"
    if known: facts += "، بترخيص %s" % lic
    if n["date"]: facts += "، آخر إصدار %s" % n["date"]
    dshort = re.sub(r"\s+", " ", desc).strip()
    full = (dshort + " " + facts + ".") if dshort else (facts + ".")
    meta = full[:157].rstrip() + ("…" if len(full) > 157 else "")
    ic = n["icon"]
    letter = n.get("letter") or next((ch for ch in name if ch.isalnum()), "?")
    ogimg = ic if ic.startswith("http") else (SITE + "icon.png")
    ld = {"@context": "https://schema.org", "@type": "SoftwareApplication", "name": name, "operatingSystem": "Android", "applicationCategory": "MobileApplication",
          "softwareVersion": n["ver"], "description": meta, "url": url, "downloadUrl": n["url"], "offers": {"@type": "Offer", "price": "0", "priceCurrency": "USD"}}
    if n["date"]: ld["dateModified"] = n["date"]
    if _mb(n["size"]): ld["fileSize"] = _mb(n["size"])
    dv0 = n.get("dev")
    if dv0: ld["author"] = {"@type": "Organization", "name": dv0[0]}
    badge = ""
    if known: badge = '<div class="v">✓ ترخيص مفتوح (<bdi dir="ltr">%s</bdi>)%s%s</div>' % (e(lic), " · بصمة SHA-256" if n["live"] else "", ((" · %s: <bdi dir=\"ltr\">%s</bdi>" % ("آخر إصدار" if n["live"] else "آخر تحديث", e(n["date"])))) if n["date"] else "")
    elif n["self"]: badge = ""
    else: badge = '<div class="v" style="background:#fef3c7;color:#92400e">ℹ الترخيص غير معلن</div>'
    note = "" if n["self"] or not n["live"] else '<p class="n">متفحّص آليًا (ترخيص مفتوح + بصمة SHA-256) لكن مش مراجَع يدويًا.<br><span dir="ltr">Checked automatically (open license + SHA-256), not manually reviewed.</span></p>'
    sha = ('<p class="n"><bdi dir="ltr">SHA-256: <code>%s</code></bdi></p>' % e(n["sha"])) if n["sha"] else ""
    shots = "".join('<img src="../../shots/%s/%s" alt="" loading="lazy">' % (e(slug(n["id"])), e(f)) for f in n.get("shots") or [])
    shotbox = ('<div class="card"><div class="sh">%s</div></div>' % shots) if shots else ""
    dv = n.get("dev"); devbox = ('<div class="card"><p class="s"><a class="l" href="../../d/%s/">تطبيقات تانية لنفس المطوّر (%d)</a><br><span dir="ltr">More apps from this developer: <bdi>%s</bdi></span></p></div>' % (e(dv[1]), dv[2], e(dv[0]))) if dv else ""
    cat = ('<div class="s">%s</div>' % e(n["cat"])) if n["cat"] else ""
    return ('<!doctype html><html lang="ar" dir="rtl"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">'
            '<title>%s</title><meta name="description" content="%s"><link rel="canonical" href="%s">'
            '<meta property="og:title" content="%s"><meta property="og:description" content="%s"><meta property="og:type" content="website">'
            '<meta property="og:url" content="%s"><meta property="og:image" content="%s">'
            '<script type="application/ld+json">%s</script><link rel="stylesheet" href="%s">'
            '<script type="importmap">{"imports":{"/nayr.js":"../../nayr.js","/nayr-wasm.js":"../../nayr-wasm.js"}}</script></head><body>'
            '<div class="top"><a href="../../">كنز | Kanz</a></div><div class="w"><div class="card"><div class="h"><div class="ai" data-i="%s"><img src="%s" alt="" onerror="this.remove()"></div>'
            '<div><h1>%s</h1>%s</div></div><p class="s">%s</p>%s'
            '<div class="g" style="margin-top:14px"><div><b><bdi dir="ltr">%s</bdi></b>الإصدار</div><div><b><bdi dir="ltr">%s</bdi></b>الحجم</div><div><b><bdi dir="ltr">%s</bdi></b>الرخصة</div></div>'
            '<a class="b o" href="kanz://app?id=%s">افتح في كنز<br><small dir="ltr">Open in Kanz</small></a>'
            '<a class="b p" data-kanz-app="%s" href="%s" rel="nofollow">تحميل APK (<bdi dir="ltr">%s</bdi>)<br><small dir="ltr">Download APK</small></a>'
            '<button class="b sh" type="button" id="shb" data-u="%s" data-t="%s"><span id="shl">مشاركة الصفحة</span><br><small dir="ltr">Share page</small></button>%s%s</div>'
            '%s%s<div class="card" style="text-align:center"><div class="qr">%s</div><p class="n">امسح الكود لفتح صفحة التطبيق<br><span dir="ltr">Scan to open this app page</span></p></div><div class="card"><p class="s">لو كنز مش متثبت عندك: <a class="l" href="../../kanz.apk">نزّل متجر كنز</a>.<br><span dir="ltr">Not installed? <a class="l" href="../../kanz.apk">Get the Kanz store</a>.</span></p>'
            '<p class="s"><a class="l" href="%s">المصدر | Source</a> · <a class="l" href="../">كل التطبيقات</a></p></div></div>%s'
            '<footer><div class="w"><a href="../../">المتجر</a><a href="../../privacy.html">الخصوصية</a>'
            '<div style="margin-top:8px">كنز — متجر تطبيقات أندرويد مفتوحة المصدر.</div></div></footer>'
            '<script defer src="../../nayr-share.js"></script><script src="../../i18n.js"></script><script defer src="../../counter.js"></script></body></html>') % (
        e(title), e(meta), e(url), e(title), e(meta), e(url), e(ogimg), json.dumps(ld, ensure_ascii=False).replace("</", "<\\/"), e(SITE + "style.css"),
        e(letter), e(n["icon"]), e(name), cat, e(desc[:300]), badge, e(n["ver"]), e(_mb(n["size"])), e(lic), urllib.parse.quote(n["id"], safe=""),
        e(n["id"]), e(n["url"]), e(_mb(n["size"])), e(url), e(title), sha, note, shotbox, devbox, qr_svg(url), e(n["src"]), SHARE_JS)

def _write(path, text):
    try:
        if open(path, encoding="utf-8").read() == text: return 0
    except Exception: pass
    os.makedirs(os.path.dirname(path), exist_ok=True)
    open(path, "w", encoding="utf-8").write(text); return 1

def _bucket(name):
    c = (name or "?")[:1].lower()
    return c if re.match(r"[a-z]", c) else ("0" if c.isdigit() else "other")

LIST_HTML = ('<!doctype html><html lang="ar" dir="rtl"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">'
             '<title>قائمة تطبيقات | كنز</title><link rel="stylesheet" href="../a/style.css"></head><body><div class="top"><a href="../">كنز | Kanz</a></div>'
             '<div class="w"><div class="card"><h1 id="t">قائمة تطبيقات</h1><ul id="u"></ul><p id="m" class="s">جاري التحميل…</p>'
             '<a class="b o" id="k" href="#">افتح القائمة في كنز<br><small dir="ltr">Open the list in Kanz</small></a>'
             '<a class="b p" href="../kanz.apk">نزّل متجر كنز<br><small dir="ltr">Get the Kanz store</small></a></div></div>'
             '<script>(function(){var h=location.hash.replace(/^#/,""),q={};h.split("&").forEach(function(x){var i=x.indexOf("=");if(i>0)q[x.slice(0,i)]=decodeURIComponent(x.slice(i+1))});'
             'var ids=(q.ids||"").split(",").filter(function(s){return /^[a-z0-9-]+$/.test(s)}).slice(0,100);var n=q.n||"قائمة تطبيقات";'
             'document.getElementById("t").textContent=n;document.title=n+" | كنز";'
             'document.getElementById("k").href="kanz://list?ids="+encodeURIComponent(ids.join(","))+"&n="+encodeURIComponent(n);'
             'var m=document.getElementById("m");if(!ids.length){m.textContent="القائمة فاضية.";return}'
             'fetch("../names.json").then(function(r){return r.json()}).then(function(N){var u=document.getElementById("u");m.textContent="";'
             'ids.forEach(function(s){var li=document.createElement("li"),a=document.createElement("a");a.className="l";a.href="../a/"+s+"/";a.textContent=N[s]||s;li.appendChild(a);u.appendChild(li)})})'
             '.catch(function(){m.textContent="تعذر تحميل الأسماء."})})();</script><script src="../i18n.js"></script></body></html>')

API_VERSION = 1
def _api_app(n, sl, gen):
    """Public JSON record for one app. Full record (all known versions) lives in api/v1/apps/<slug>.json."""
    vers = [{"version": v[0], "date": (v[1] or "")[:10], "file": v[2], "size": v[3], "sha256": v[4], "url": v[5],
             "prerelease": bool(v[7]), "removed_upstream": bool(v[8])} for v in n.get("vers") or [] if len(v) >= 9]
    if not vers and n.get("url"):
        vers = [{"version": n["ver"], "date": n["date"], "file": n["url"].rsplit("/", 1)[-1], "size": int(n["size"] or 0), "sha256": n["sha"], "url": n["url"], "prerelease": False, "removed_upstream": False}]
    dv = n.get("dev")
    return {"id": n["id"], "slug": sl, "name": n["name"], "description": n["desc"][:600], "category": n["cat"], "license": n["lic"] or None,
            "latest_version": n["ver"], "latest_size": int(n["size"] or 0), "latest_sha256": n["sha"] or None, "updated": n["date"] or None,
            "kind": "live" if n["live"] else "baked", "page": SHARE + "a/" + sl + "/", "qr_png": SITE + "a/" + sl + "/qr.png",
            "apk": n["url"], "source_url": n["src"] if n["src"] not in (SITE, SHARE) else None, "developer_group": dv[0] if dv else None, "screenshots": [SITE + "shots/" + sl + "/" + f for f in n.get("shots") or []], "versions": vers, "generated": gen}

SCHEMA = {"$schema": "http://json-schema.org/draft-07/schema#", "title": "Kanz app record", "type": "object",
          "required": ["id", "slug", "name", "latest_version", "apk", "page"],
          "properties": {"id": {"type": "string", "description": "owner/repo for live apps, Android package name for baked ones"}, "slug": {"type": "string"},
                         "name": {"type": "string"}, "description": {"type": "string"}, "category": {"type": "string"}, "license": {"type": ["string", "null"], "description": "SPDX id, null if not declared"},
                         "latest_version": {"type": "string"}, "latest_size": {"type": "integer", "description": "bytes"}, "latest_sha256": {"type": ["string", "null"]},
                         "updated": {"type": ["string", "null"], "description": "YYYY-MM-DD of latest release"}, "kind": {"enum": ["live", "baked"], "description": "live = checked by the crawler every run, baked = from a static snapshot"},
                         "page": {"type": "string"}, "qr_png": {"type": "string"}, "apk": {"type": "string"}, "source_url": {"type": ["string", "null"]}, "developer_group": {"type": ["string", "null"]}, "screenshots": {"type": "array", "items": {"type": "string"}, "description": "small webp copies, F-Droid apps only, may be empty"},
                         "versions": {"type": "array", "items": {"type": "object", "properties": {"version": {"type": "string"}, "date": {"type": "string"}, "file": {"type": "string"}, "size": {"type": "integer"},
                                      "sha256": {"type": "string"}, "url": {"type": "string"}, "prerelease": {"type": "boolean"}, "removed_upstream": {"type": "boolean"}}}},
                         "generated": {"type": "string"}}}

def _api_files(out, api, gen):
    w = 0
    slim = [{k: a[k] for k in ("id", "slug", "name", "category", "license", "latest_version", "latest_size", "latest_sha256", "updated", "kind", "page", "apk")} for a in api]
    slim.sort(key=lambda a: a["name"].lower())
    idx = {"api_version": API_VERSION, "generated": gen, "count": len(slim), "app_url_template": SITE + "api/v1/apps/{slug}.json", "apps": slim}
    w += _write(os.path.join(out, "api", "v1", "index.json"), json.dumps(idx, ensure_ascii=False, separators=(",", ":")))
    w += _write(os.path.join(out, "api", "v1", "schema.json"), json.dumps(SCHEMA, ensure_ascii=False, indent=1))
    w += _write(os.path.join(out, "api", "index.html"), '<!doctype html><meta charset="utf-8"><meta http-equiv="refresh" content="0;url=../developers/api/"><a href="../developers/api/">developers api</a>')
    w += _write(os.path.join(out, "developers", "index.html"), SUBMIT_HTML)
    w += _write(os.path.join(out, "developers", "api", "index.html"), DEV_HTML.replace("@SITE@", SITE).replace("@COUNT@", str(len(slim))))
    return w

SUBMIT_HTML = r"""<!doctype html>
<html lang="ar" dir="rtl">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>قدّم تطبيقك إلى كنز | Submit your app</title>
<meta name="description" content="كنز متجر تطبيقات أندرويد مفتوحة المصدر. ابعت لينك تطبيقك، بنفحصه، وبيظهر للمستخدمين مجانًا.">
<meta name="theme-color" content="#2e1f9e">
<link rel="icon" href="../icon.png">
<style>
:root{--ink:#0f172a;--sub:#5b6478;--bg:#f4f6fb;--p:#4f46e5;--p1:#2e1f9e;--p2:#7c3aed;--ok:#0f7b4f;--no:#b42318;--line:#e3e8f2}
*{box-sizing:border-box;margin:0;padding:0}
html{-webkit-text-size-adjust:100%}
body{font-family:system-ui,-apple-system,"Segoe UI",Tahoma,"Noto Naskh Arabic","Noto Sans Arabic",sans-serif;background:var(--bg);color:var(--ink);line-height:1.85;font-size:16px}
a{color:var(--p)}
.wrap{max-width:672px;margin:0 auto;padding:0 16px}
header{background:linear-gradient(135deg,var(--p1),var(--p2));color:#fff}
.nav{display:flex;align-items:center;gap:10px;padding:12px 16px;font-weight:700}
.nav img{width:30px;height:30px;border-radius:9px;display:block}
.nav .sp{flex:1}
.nav a{color:#e7e9ff;text-decoration:none;font-size:14px}
.hero{padding:22px 16px 30px}
.hero h1{font-size:27px;line-height:1.35}
.hero p.lead{margin-top:10px;color:#dfe3ff;font-size:15px}
.field{display:block;margin-top:18px}
.field input{width:100%;min-height:54px;border-radius:14px;border:0;padding:0 16px;font:inherit;font-size:16px;color:var(--ink);background:#fff;direction:ltr;text-align:left}
.field input::placeholder{color:#8b93a7}
.btn{display:flex;align-items:center;justify-content:center;min-height:56px;margin-top:10px;border-radius:16px;background:#fff;color:var(--p1);font-weight:800;font-size:18px;text-decoration:none;box-shadow:0 8px 20px rgba(15,23,42,.18);border:0;width:100%;font-family:inherit;cursor:pointer}
.btn:active{transform:translateY(1px)}
.btn.ghost{background:rgba(255,255,255,.14);color:#fff;box-shadow:none;min-height:48px;font-size:15px;font-weight:700;border:1px solid rgba(255,255,255,.4);margin-top:12px}
.hint{margin-top:10px;font-size:13px;color:#c9cfff}
main{padding:18px 0 40px}
.card{background:#fff;border-radius:18px;padding:18px;margin-top:14px;box-shadow:0 1px 3px rgba(15,23,42,.07)}
h2{font-size:19px;margin-bottom:10px}
ol.steps{list-style:none;counter-reset:s}
ol.steps li{counter-increment:s;position:relative;padding-inline-start:42px;margin-bottom:14px;font-size:15px}
ol.steps li:last-child{margin-bottom:0}
ol.steps li::before{content:counter(s);position:absolute;inset-inline-start:0;top:2px;width:28px;height:28px;border-radius:50%;background:var(--p1);color:#fff;font-weight:700;font-size:14px;display:flex;align-items:center;justify-content:center}
ol.steps b{display:block}
ul.list{list-style:none}
ul.list li{position:relative;padding-inline-start:26px;margin-bottom:10px;font-size:15px}
ul.list li:last-child{margin-bottom:0}
ul.list li::before{position:absolute;inset-inline-start:0;top:0;font-weight:800}
ul.list.yes li::before{content:"✓";color:var(--ok)}
ul.list.no li::before{content:"✕";color:var(--no)}
p.s{font-size:14px;color:var(--sub)}
p.s + p.s{margin-top:8px}
.dl{display:flex;align-items:center;justify-content:center;min-height:52px;margin:12px 0 6px;border-radius:14px;background:var(--p);color:#fff;font-weight:800;font-size:16px;text-decoration:none}
.dl:active{transform:translateY(1px)}
.lnk{display:flex;align-items:center;justify-content:space-between;gap:10px;min-height:52px;margin-top:12px;padding:0 16px;border-radius:14px;background:#fff;border:1px solid var(--line);color:var(--ink);font-weight:700;font-size:15px;text-decoration:none}
.lnk .a{color:var(--p);font-weight:700}
.two{display:grid;gap:12px}
@media(min-width:560px){.two{grid-template-columns:1fr 1fr}}
.mini{background:#fff;border-radius:14px;padding:14px;font-size:14px;box-shadow:0 1px 3px rgba(15,23,42,.07)}
.mini b{display:block;margin-bottom:4px}
.tl{list-style:none;font-size:15px}
.tl li{position:relative;padding-inline-start:18px;margin-bottom:8px}
.tl li::before{content:"";position:absolute;inset-inline-start:0;top:11px;width:7px;height:7px;border-radius:50%;background:var(--p)}
footer{border-top:1px solid var(--line);padding:18px 0 34px;font-size:13px;color:var(--sub)}
footer a{color:var(--sub);text-decoration:none;border-bottom:1px solid var(--line);margin-inline-end:14px;display:inline-block;margin-bottom:6px}
.en{direction:ltr;text-align:left}
.en h2,.en ul.list li{padding-inline-start:0}
.en ul.list li{padding-left:24px}
</style>
</head>
<body>
<header>
  <div class="wrap nav">
    <a href="../"><img src="../icon.png" alt="كنز" width="30" height="30"></a>
    <a href="../">كنز | Kanz</a>
    <span class="sp"></span>
    <a href="https://github.com/ibra8y3-web/kanz/issues?q=is%3Aissue+label%3Asubmit-app">حالة الطلبات</a>
  </div>
  <div class="wrap hero">
    <h1>قدّم تطبيقك إلى كنز</h1>
    <p class="lead">لو عندك تطبيق أندرويد مفتوح المصدر، ابعتلنا لينكه. بنفحصه، ولو مطابق للشروط بيظهر في المتجر ويوصله المستخدمين — مجانًا، ومن غير رسوم ولا اتفاقات.</p>
    <label class="field"><input id="repo" type="text" inputmode="url" autocomplete="off" placeholder="github.com/owner/repo" aria-label="رابط المشروع"></label>
    <button class="btn" id="go" type="button">قدّم تطبيقك</button>
    <p class="hint">التقديم بيتم على GitHub، والحساب مجاني. الخطوات كلها بتاخد حوالي دقيقتين. اكتب لينك المستودع فوق واضغط «قدّم تطبيقك»، والصفحة هتتابع الطلب وتوريك الكود لما البوت يرد.</p>
  </div>
</header>

<main class="wrap">

  <section class="card" id="watch" hidden>
    <h2>متابعة الطلب</h2>
    <p class="s" id="vstatus">مستني رد البوت على طلبك…</p>
    <p class="s" id="vapk" hidden></p>
    <p class="s" id="vissue" hidden>مقدرتش ألاقي الكود لسه. الطلب بتاعك موجود هنا: <a id="vissuelink" href="#" target="_blank" rel="noopener">افتح الطلب</a> — والبوت بيرد عليه بكودك، وحطه في ملف <span dir="ltr">KANZ-VERIFY.txt</span> في جذر المستودع.</p>
    <div id="codewrap" hidden>
      <p class="s">كودك: <span class="codebox" dir="ltr" id="codeout"></span></p>
      <a class="dl" id="dlcode" href="#" download="KANZ-VERIFY.txt">تحميل KANZ-VERIFY.txt بالكود</a>
      <p class="s">حط الملف زي ما هو في جذر المستودع (جنب README). التحقق بيتم في التشغيل اللي بعده.</p>
    </div>
  </section>


  <section class="card">
    <h2>الخطوات</h2>
    <ol class="steps">
      <li><b>اتأكد إن المشروع مطابق للشروط</b>ترخيص مفتوح ظاهر في صفحة المشروع، الكود متاح للعامة، وفيه Release متاج (tagged) ومعاه ملف APK جاهز للتثبيت. لو تطبيقك على F-Droid، صفحة التطبيق هناك كفاية.</li>
      <li><b>حط لينك المشروع فوق واضغط «قدّم تطبيقك»</b>الطلب بيتفتح على GitHub باللينك، وتأكد فيه إنك صاحب التطبيق أو معاك تصريح، وبعدها ابعت. الطلب بيتسجل في طابور المراجعة على طول.</li>
      <li><b>حط كود البوت في ملف الإثبات</b>البوت بيرد على نفس الطلب (Issue) بكود شكله <span dir="ltr">kanz-</span> وبعده 16 حرف، والصفحة دي هتوريك الكود وتنزّل لك الملف بيه. ارفعه في جذر المستودع باسم <span dir="ltr">KANZ-VERIFY.txt</span>.</li>
    </ol>
  </section>

  <section class="card">
    <h2>إيه اللي بنقبله</h2>
    <ul class="list yes">
      <li>ترخيص مفتوح معروف (MIT، Apache-2.0، GPL…)، والكود متاح للعامة.</li>
      <li>Release متاج (tagged) وفيه ملف APK جاهز للتثبيت.</li>
      <li>من غير أدوات تتبع ولا إعلانات.</li>
      <li>تطبيق مجاني بالكامل، من غير اشتراك إجباري ولا نسخة مدفوعة.</li>
    </ul>
    <p class="s" style="margin-top:12px">ومش بنقبل:</p>
    <ul class="list no">
      <li>تطبيقات مقرصنة أو معدّلة أو مأخوذة من متجر مدفوع.</li>
      <li>مستودعات خاصة أو كود مش متاح.</li>
      <li>رابط APK لوحده من غير كود مصدر.</li>
      <li>تطبيق فيه تتبع أو إعلانات.</li>
    </ul>
  </section>

  <section class="card">
    <h2>بعد ما تبعت إيه بيحصل</h2>
    <ul class="tl">
      <li><b>على طول:</b> الطلب بيتسجل، وبيوصلك رد على نفس الطلب.</li>
      <li><b>خلال حوالي نص ساعة:</b> المحرك بيفحص الترخيص، وبصمة الملف (SHA-256)، والصلاحيات الخطيرة، وأدوات التتبع، وتوقيع الـ APK.</li>
      <li><b>لو عدّى:</b> التطبيق بينزل في المتجر.</li>
      <li><b>لو محتاج مراجعة:</b> التطبيقات الجديدة، أو اللي فيها ملاحظة، بيشوفها صاحب المتجر قبل النشر — الوقت هنا بيعتمد عليه، ومفيش مدة ثابتة.</li>
      <li><b>لو مش مطابق:</b> بيوصلك في نفس الطلب إيه الناقص بالظبط.</li>
      <li><b>بعد كده:</b> كل نسخة جديدة بتنزل لوحدها — مش محتاج تبعت تاني.</li>
    </ul>
    <a class="lnk" href="https://github.com/ibra8y3-web/kanz/issues?q=is%3Aissue+label%3Asubmit-app">حالة طلبات التقديم <span class="a">افتح</span></a>
  </section>

  <section class="card" id="verify">
    <h2>إثبات إن التطبيق بتاعك</h2>
    <p class="s">لو قدّمت من حساب صاحب المستودع على GitHub، أو من حساب متعاون فيه، التحقق بيتم تلقائيًا — مش محتاج الملف.</p>
    <p class="s">في كل الحالات التانية (GitLab، Codeberg، أو حد قدّم بدالك)، البوت هيرد عليك في نفس الطلب بكود شكله <span dir="ltr">kanz-</span> وبعده 16 حرف، وهو اللي بيثبت إنك صاحبه:</p>
    <ul class="tl">
      <li><b>ابعت طلب التقديم:</b> الطلب بيتفتح على GitHub من الزرار اللي فوق، والبوت بيرد عليه بتعليق فيه كودك.</li>
      <li><b>كودك مصدره تعليق البوت:</b> الصفحة بتقرا التعليق من الطلب وتوريك الكود، ومفيش أي كود بيتولّد هنا.</li>
      <li><b>حطه في ملف الإثبات:</b> حمّل الملف من الكارت اللي فوق بعد ما الكود يظهر، وارفعه زي ما هو باسم <span dir="ltr">KANZ-VERIFY.txt</span> في جذر المستودع (جنب README).</li>
    </ul>
    <a class="lnk" href="../KANZ-VERIFY-guide.txt" download="طريقة إثبات الملكية.txt" data-save="full">الشرح</a>
    <p class="s">الكود بيجي من تعليق البوت بس، والصفحة دي بتوريهولك وتنزّل الملف بيه. التحقق بيتم في التشغيل اللي بعده.</p>
  </section>

  <section class="card">
    <h2>مش عندك حساب GitHub؟</h2>
    <div class="two">
      <div class="mini"><b>اعمل حساب</b>الحساب مجاني وبياخد دقيقتين، ومش محتاج كارت. <a href="https://github.com/signup">github.com/signup</a></div>
      <div class="mini"><b>أو خلّي حد يقدّم بدالك</b>أي حد عنده حساب يقدر يفتح الطلب ويحط اللينك، بشرط يكون معاك تصريح بالتطبيق — النموذج فيه تأكيد على كده.</div>
    </div>
  </section>

  <section class="card">
    <h2>بتطوّر ومحتاج الداتا؟</h2>
    <p class="s">بيانات المتجر كلها متاحة كملفات JSON للقراءة، من غير مفتاح ولا تسجيل: <a href="api/">واجهة المطورين (API)</a>.</p>
  </section>

  <section class="card en">
    <h2>Submit your app (English)</h2>
    <p class="s" style="margin-bottom:10px">Kanz is an open-source Android app store. If your app is open source, send us the link and it can be listed for free.</p>
    <ul class="list yes" style="margin-bottom:10px">
      <li>Public source code with an open license (MIT, Apache-2.0, GPL…).</li>
      <li>A tagged release carrying an installable APK, or an F-Droid page.</li>
      <li>No trackers and no ads.</li>
      <li>Free to use, with no mandatory paid tier.</li>
    </ul>
    <p class="s">Submit through the issue form (a free GitHub account is needed; someone else may submit on your behalf with your permission). Within about 30 minutes the crawler checks the license, the SHA-256, risky permissions, trackers and the APK signature; passing apps are listed, new or flagged ones wait for the store owner's review, and anything missing is reported on the issue. Ownership is proven by submitting from the repository owner's account, or by placing the code the bot posts on your submission issue in <code>KANZ-VERIFY.txt</code> at the repository root. This page watches the issue for you and hands you the file with the bot's code in it.</p>
    <p class="s" style="margin-top:10px"><a href="https://github.com/ibra8y3-web/kanz/issues/new?template=submit-app.yml&amp;title=Submit%20app">Open the submission form</a> · <a href="../KANZ-VERIFY-guide.txt" download="طريقة إثبات الملكية.txt" data-save="full">Explanation</a></p>
  </section>

</main>

<footer>
  <div class="wrap">
    <a href="../">المتجر</a><a href="api/">واجهة المطورين</a><a href="../privacy.html">الخصوصية</a>
    <div style="margin-top:8px">كنز — متجر تطبيقات أندرويد مفتوحة المصدر.</div>
  </div>
</footer>
<script>
(function(){
  var base='https://github.com/ibra8y3-web/kanz/issues/new?template=submit-app.yml&title=Submit%20app';
  var input=document.getElementById('repo'), go=document.getElementById('go');
  function open(){
    var v=(input.value||'').trim();
    var url=base;
    if(v){ url+='&link='+encodeURIComponent(v); }
    window.open(url,'_blank','noopener');
  }
  go.addEventListener('click',open);
  input.addEventListener('keydown',function(e){ if(e.key==='Enter'){ e.preventDefault(); open(); } });
})();
</script>

<script>
(function(){
  var REPO = 'ibra8y3-web/kanz';
  var API = 'https://api.github.com/repos/' + REPO;
  var FORM = 'https://github.com/' + REPO + '/issues/new?template=submit-app.yml&title=Submit%20app';
  var input = document.getElementById('repo');
  var go = document.getElementById('go');
  var card = document.getElementById('watch');
  var statusEl = document.getElementById('vstatus');
  var apkEl = document.getElementById('vapk');
  var issueEl = document.getElementById('vissue');
  var issueA = document.getElementById('vissuelink');
  var wrap = document.getElementById('codewrap');
  var out = document.getElementById('codeout');
  var dl = document.getElementById('dlcode');
  var timer = null, tries = 0, MAX = 9, GAP = 20000;

  function norm(v){
    var s = (v || '').trim().toLowerCase();
    s = s.split('#')[0].split('?')[0];
    s = s.replace(/^[a-z]+:\/\//, '');
    if (s.indexOf('git@') === 0) s = s.slice(4);
    if (/^[a-z0-9.-]+:/.test(s)) s = s.replace(':', '/');
    s = s.replace(/^www\./, '');
    s = s.replace(/\/+$/, '');
    if (/\.git$/.test(s)) s = s.slice(0, -4);
    s = s.replace(/\/+$/, '');
    var hosts = ['github.com/', 'gitlab.com/', 'codeberg.org/'];
    for (var i = 0; i < hosts.length; i++){ if (s.indexOf(hosts[i]) === 0){ s = s.slice(hosts[i].length); break; } }
    return s;
  }
  function say(t){ statusEl.textContent = t; }
  function show(){ card.hidden = false; card.scrollIntoView({behavior: 'smooth', block: 'start'}); }

  function save(text){
    var blob = new Blob([text], {type: 'application/octet-stream'});
    var url = URL.createObjectURL(blob);
    var a = document.createElement('a');
    a.href = url; a.download = 'KANZ-VERIFY.txt'; a.rel = 'noopener';
    document.body.appendChild(a); a.click();
    setTimeout(function(){ URL.revokeObjectURL(url); a.remove(); }, 4000);
  }
  function found(code, issue){
    wrap.hidden = false;
    issueEl.hidden = true;
    out.textContent = code;
    dl.onclick = function(ev){ ev.preventDefault(); save(code + '\n'); };
    say('الكود وصل من البوت. حمّل الملف وحطه في جذر المستودع.');
  }
  function timeout(issueUrl){
    say('البوت لسه ما ردش على الطلب. مش مشكلة: الرد بيوصلك في تعليق على الطلب نفسه، وبيتم التحقق في التشغيل اللي بعده.');
    if (issueUrl){ issueEl.hidden = false; issueA.href = issueUrl; }
  }
  function issueOf(body, n){
    var m = (body || '').match(/kanz-[0-9a-f]{16}/);
    return m ? m[0] : null;
  }
  function checkApk(link){
    if (!link || !/^[a-z0-9._-]+\/[a-z0-9._-]+$/.test(link)) return;
    fetch('https://api.github.com/repos/' + link + '/releases?per_page=10').then(function(r){ return r.json(); }).then(function(rs){
      if (!rs || !rs.length){ apkEl.hidden = false; apkEl.textContent = 'المستودع ده مفيهوش Releases. كنز بينشر التطبيقات اللي ليها Release متاج (tagged) وفيه ملف APK جاهز للتثبيت — من غيره الطلب بيترفض.'; return; }
      var ok = rs.some(function(rel){ return (rel.assets || []).some(function(a){ return /\.apk$/i.test(a.name || ''); }); });
      apkEl.hidden = false;
      apkEl.textContent = ok ? 'المستودع فيه Release متاج وفيه ملف APK — ده المطلوب.' : 'في Releases بس مفيش ملف APK جوه أي واحد منهم. كنز محتاج Release متاج فيه APK جاهز للتثبيت.';
    }).catch(function(){});
  }
  function tick(link){
    tries++;
    fetch(API + '/issues?state=all&per_page=50&sort=created&direction=desc').then(function(r){ return r.json(); }).then(function(list){
      if (!Array.isArray(list)) throw new Error('bad list');
      var hit = null;
      for (var i = 0; i < list.length; i++){
        var it = list[i];
        if (it.pull_request) continue;
        var body = (it.body || '').toLowerCase();
        if (body.indexOf(link) >= 0){ hit = it; break; }
      }
      if (!hit){ return retry(link); }
      return fetch(API + '/issues/' + hit.number + '/comments?per_page=100').then(function(r){ return r.json(); }).then(function(cs){
        var code = null;
        (cs || []).forEach(function(c){ if (!code) code = issueOf(c.body, hit.number); });
        if (code){ found(code, hit.html_url); return; }
        return retry(link, hit.html_url);
      });
    }).catch(function(){ retry(link); });
  }
  function retry(link, issueUrl){
    if (tries >= MAX){ timeout(issueUrl); return; }
    say('لسه مستني رد البوت… (' + tries + ' من ' + MAX + ')');
    timer = setTimeout(function(){ tick(link); }, GAP);
  }
  function start(){
    var v = (input.value || '').trim();
    var link = norm(v);
    if (!link){ input.scrollIntoView({behavior: 'smooth', block: 'center'}); input.focus(); return; }
    clearTimeout(timer); tries = 0;
    show(); wrap.hidden = true; issueEl.hidden = true; apkEl.hidden = true;
    say('مستني رد البوت على طلبك…');
    checkApk(link);
    tick(link);
  }
  if (go) go.addEventListener('click', function(){ setTimeout(start, 1200); });
  if (input) input.addEventListener('keydown', function(e){ if (e.key === 'Enter'){ setTimeout(start, 1200); } });
})();
</script>
</body>
</html>
"""

DEV_HTML = """<!doctype html><html lang="ar" dir="rtl"><head><base href="../"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>واجهة المطورين | Kanz Developer API</title><link rel="stylesheet" href="../a/style.css">
<style>pre{direction:ltr;text-align:left;background:#1c1b29;color:#e8e6ff;padding:12px;border-radius:10px;overflow:auto;font-size:12px}code{direction:ltr}.en{direction:ltr;text-align:left}</style></head><body>
<div class="top"><a href="../">كنز | Kanz</a></div><div class="w">
<div class="card"><h1>واجهة المطورين (API مفتوحة)</h1>
<p class="s">بيانات المتجر كلها متاحة كملفات JSON ثابتة، قراءة بس، <b>من غير مفتاح ولا تسجيل</b>. أي برنامج يقدر يسحبها ويدمجها. الملفات بتتحدّث مع كل تشغيل للمحرك (حوالي كل 30 دقيقة). مفيش حد رسمي للاستخدام، بس اطلب بحساب (cache) وما تعملش طلبات كتير ورا بعض: الاستضافة على GitHub Pages.</p>
<ul>
<li><a class="l" href="../api/v1/index.json">api/v1/index.json</a>: فهرس كل التطبيقات (@COUNT@) بحقول مختصرة.</li>
<li><code>api/v1/apps/&lt;slug&gt;.json</code>: سجل كامل لتطبيق، بكل النسخ المعروفة والبصمات.</li>
<li><a class="l" href="../api/v1/schema.json">api/v1/schema.json</a>: وصف الحقول (JSON Schema).</li>
<li><a class="l" href="../sitemap.xml">sitemap.xml</a> · <a class="l" href="../app.json">app.json</a> (نسخة تطبيق كنز).</li>
</ul>
<p class="s">الروابط ثابتة (v1). لو الشكل اتغيّر بشكل يكسر التوافق هيبقى v2 ومعاه v1 شغّال لفترة. دعم CORS: GitHub Pages بيرجّع Access-Control-Allow-Origin: * للملفات الثابتة، فالمتصفح يقدر يقرأها مباشرة.</p>
<pre>curl -s @SITE@api/v1/index.json | jq '.apps[0]'
curl -s @SITE@api/v1/apps/&lt;slug&gt;.json | jq '.versions[0]'</pre>
<p class="s">الـslug = اسم التطبيق بحروف صغيرة وشرطات + أول 6 حروف من SHA-1 للمعرّف (موجود في كل سجل في الفهرس).</p>
<p class="s">الترخيص والبصمة: كل تطبيق عنده حقل license (معرّف SPDX أو null لو غير معلن) وsha256 للنسخ. التطبيقات من نوع live بتتفحص آليًا في كل تشغيل؛ baked من لقطة ثابتة وبياناتها قد تكون أقدم.</p>
<h2>إضافة بيانات ودمجها</h2>
<ul><li>لإضافة تطبيق: افتح Issue بنموذج «إضافة تطبيق إلى كنز» في المستودع وحط الرابط — GitHub أو GitLab أو Codeberg أو صفحة التطبيق على F-Droid — والمحرك بيفحصه (ترخيص مفتوح + APK + SHA-256 + صلاحيات) ويرد على الـ Issue بالنتيجة. تطبيقات المطورين الموثوقين بتدخل تلقائيًا، وغيرهم بيستنى مراجعة صاحب المتجر. لإثبات ملكية المستودع: حط الكود اللي البوت بيديهولك في ملف KANZ-VERIFY.txt في جذر المستودع.</li>
<li>للدمج في نظامك: اسحب <code>index.json</code> دوريًا وقارن <code>latest_version</code> وupdated. ملفات data/ و docs/ في المستودع بتتولد من المحرك وأي تعديل يدوي عليها بيتكتب فوقه، فالمساهمة بتتم عن طريق نموذج الإضافة أو بفتح Issue/PR على كود المحرك (crawler/).</li></ul></div>
<div class="card en"><h1>Developer API (open, read-only)</h1>
<p class="s">The whole catalog is published as static JSON. <b>No API key or sign-up is needed</b> for read access: the store is open source, so there is nothing to protect. Files refresh on every crawler run (about every 30 minutes). There is no official rate limit, but cache responses and be gentle: it is hosted on GitHub Pages.</p>
<ul><li><code>GET api/v1/index.json</code>: slim index of all @COUNT@ apps.</li><li><code>GET api/v1/apps/{slug}.json</code>: full record with every known version and SHA-256.</li><li><code>GET api/v1/schema.json</code>: JSON Schema.</li></ul>
<p class="s">URLs are stable under /v1/. Breaking changes will ship as /v2/. GitHub Pages serves static files with permissive CORS headers, so browsers can read them directly. Each record has <code>kind</code>: <code>live</code> (checked by the crawler each run) or <code>baked</code> (static snapshot, may be older). <code>license</code> is an SPDX id or null if undeclared.</p>
<p class="s">To add an app, open an issue with the "Submit an app to Kanz" form and paste the link (GitHub, GitLab, Codeberg, or the app's F-Droid page). The crawler checks it (open license + APK + SHA-256 + permissions) and replies on the issue; trusted developers are listed automatically, others wait for the owner's review. To prove repo ownership, place the bot's code in a KANZ-VERIFY.txt file at the repo root. To merge the data into your own system, poll index.json and compare <code>latest_version</code>/<code>updated</code>. Files in data/ and docs/ are generated and overwritten by the crawler, so contribute through the submit form or issues/PRs against crawler/.</p></div>
</div><footer><div class="w"><a href="../">المتجر</a><a href="api/">واجهة المطورين</a><a href="../privacy.html">الخصوصية</a><div style="margin-top:8px">كنز — متجر تطبيقات أندرويد مفتوحة المصدر.</div></div></footer><script src="../i18n.js"></script></body></html>"""

def generate(apps, out, icon_file, limit=None):
    """apps: public live app dicts. Returns (files_written, total_pages)."""
    items = list(live_items(apps, icon_file, out)); live_ids = {i["id"] for i in items}
    items += [b for b in baked_items(out) if b["id"] not in live_ids]
    all_items = items
    if limit: items = items[:limit]
    wrote = 0; rows = []; names = {}
    groups = {}
    for n in items: groups.setdefault(dev_key(n["id"]), []).append(n)
    groups = {k: v for k, v in groups.items() if len(v) >= 2}
    for k, v in groups.items():
        for n in v: n["dev"] = (k, slug(k), len(v))
    gen = datetime.datetime.utcnow().strftime("%Y-%m-%dT%H:%M:%SZ"); api = []
    for n in items:
        sl = slug(n["id"])
        sdir = os.path.join(out, "shots", sl)
        n["shots"] = sorted(f for f in os.listdir(sdir) if f.endswith(".webp")) if os.path.isdir(sdir) else []
        api.append(_api_app(n, sl, gen))
        wrote += _write(os.path.join(out, "api", "v1", "apps", sl + ".json"), json.dumps(api[-1], ensure_ascii=False, separators=(",", ":"), sort_keys=True))
        png = qr_png(SHARE + "a/" + sl + "/")
        if png: wrote += _write_bytes(os.path.join(out, "a", sl, "qr.png"), png)
        wrote += _write(os.path.join(out, "a", sl, "index.html"), render(n))
        rows.append((n["name"], sl, n["date"])); names[sl] = n["name"]
    rows.sort(key=lambda r: r[0].lower())
    buckets = {}
    for r in rows: buckets.setdefault(_bucket(r[0]), []).append(r)
    li = "".join('<a href="b/%s.html">%s (%d)</a>' % (k, html.escape(k.upper()) if k != "other" else "أخرى", len(v)) for k, v in sorted(buckets.items()))
    wrote += _write(os.path.join(out, "a", "style.css"), CSS)
    wrote += _write(os.path.join(out, "a", "index.html"),
        '<!doctype html><html lang="ar" dir="rtl"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>كل التطبيقات | كنز</title>'
        '<meta name="description" content="تصفح %d تطبيق أندرويد مفتوح المصدر ومجاني في متجر كنز - تحميل APK مباشر وبصمة SHA-256 لكل نسخة.">'
        '<link rel="canonical" href="%sa/"><link rel="stylesheet" href="style.css"></head><body><div class="top"><a href="../">كنز | Kanz</a></div>'
        '<div class="w"><div class="card bk"><h1>كل التطبيقات (%d)</h1>%s</div></div><script src="../i18n.js"></script></body></html>' % (len(rows), SHARE, len(rows), li))
    for k, v in buckets.items():
        ul = "".join('<li><a class="l" href="../%s/">%s</a></li>' % (sl, html.escape(nm)) for nm, sl, _ in v)
        wrote += _write(os.path.join(out, "a", "b", k + ".html"),
            '<!doctype html><html lang="ar" dir="rtl"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>تطبيقات بحرف %s | كنز</title>'
            '<meta name="description" content="%d تطبيق أندرويد مفتوح المصدر يبدأ اسمه بحرف %s - تحميل APK مجاني ومباشر من متجر كنز.">'
            '<link rel="canonical" href="%sa/b/%s.html"><link rel="stylesheet" href="../style.css"></head><body><div class="top"><a href="../../">كنز | Kanz</a></div>'
            '<div class="w"><div class="card"><h1>%s (%d)</h1><ul>%s</ul><p class="s"><a class="l" href="../">كل الحروف</a></p></div></div><script src="../../i18n.js"></script></body></html>' % (html.escape(k.upper()), len(v), html.escape(k.upper()), SHARE, k, html.escape(k.upper()), len(v), ul))
    for k, v in groups.items():
        v = sorted(v, key=lambda x: x["name"].lower())[:300]
        ul = "".join('<li><a class="l" href="../../a/%s/">%s</a></li>' % (slug(x["id"]), html.escape(x["name"])) for x in v)
        wrote += _write(os.path.join(out, "d", slug(k), "index.html"),
            '<!doctype html><html lang="ar" dir="rtl"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>تطبيقات %s | كنز</title>'
            '<meta name="description" content="تطبيقات أندرويد مفتوحة المصدر من %s على متجر كنز - تحميل APK مباشر ومجاني.">'
            '<link rel="canonical" href="%sd/%s/"><link rel="stylesheet" href="../../a/style.css"></head><body><div class="top"><a href="../../">كنز | Kanz</a></div>'
            '<div class="w"><div class="card"><h1><bdi dir="ltr">%s</bdi></h1><p class="n">تطبيقات مجمّعة حسب صاحب المستودع أو اسم الحزمة (مش دايمًا نفس المطوّر بالظبط).</p><ul>%s</ul></div></div><script src="../../i18n.js"></script></body></html>' % (html.escape(k), html.escape(k), SHARE, slug(k), html.escape(k), ul))
    wrote += _api_files(out, api, gen)
    wrote += _write(os.path.join(out, "names.json"), json.dumps(names, ensure_ascii=False, separators=(",", ":"), sort_keys=True))
    wrote += _write(os.path.join(out, "l", "index.html"), LIST_HTML)
    wrote += fd_feed(all_items, out)
    sm = ['<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">', "<url><loc>%s</loc></url>" % SITE, "<url><loc>%sa/</loc></url>" % SITE]
    for k in sorted(buckets): sm.append("<url><loc>%sa/b/%s.html</loc></url>" % (SITE, k))
    sm.append("<url><loc>%sdevelopers/</loc></url>" % SITE)
    sm.append("<url><loc>%sdevelopers/api/</loc></url>" % SITE)
    for k in sorted(groups): sm.append("<url><loc>%sd/%s/</loc></url>" % (SITE, slug(k)))
    for nm, sl, d in rows:
        sm.append("<url><loc>%sa/%s/</loc>%s</url>" % (SITE, sl, "<lastmod>%s</lastmod>" % d if re.match(r"\d{4}-\d\d-\d\d$", d or "") else ""))
    sm.append("</urlset>")
    wrote += _write(os.path.join(out, "sitemap.xml"), "\n".join(sm))
    wrote += _write(os.path.join(out, "robots.txt"), "User-agent: *\nAllow: /\nSitemap: %ssitemap.xml\n" % SITE)
    return wrote, len(rows)


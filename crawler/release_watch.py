#!/usr/bin/env python3
"""Release watch: notice a new upstream release in minutes instead of waiting for the
recheck rotation to reach that app.

Why it exists. A cycle rechecks at most `recheck_per_cycle` apps (3,000 of the 10,015
GitHub apps), oldest `checked` first, so an app that publishes a release today can wait a
day or more for its turn: CinemaX-Player build.152 was published at 21:38Z and the cycle
that ran at 22:33Z never looked at it. This script asks GitHub the only question that
matters - has this repo's release list changed since we last looked - with a conditional
request against the ETag the crawler already stored for that repo. GitHub answers 304 for
"nothing new", and a 304 does not count against the API rate limit
(https://docs.github.com/en/rest/using-the-rest-api/best-practices-for-using-the-rest-api).
In practice, though, a conditional request only comes back 304 when the ETag was issued to
the same credential that sends it, and the crawler stores the ETags of a workflow token that
is replaced on every run: measured on 2026-12-27, a pass of 4,704 apps was charged 4,782
requests, so every one of them came back 200. The pass is therefore budgeted: it spends at
most `max_requests_per_run` and always leaves `reserve_requests` in the hour for the
crawler, which draws from the same bucket.

What it does not do. It never writes the catalog and never touches data/state.json, so it
cannot disturb the rotation's `checked` order and cannot publish anything a full cycle
would not have published. When it finds an app whose upstream has an APK the catalog does
not have, it asks the crawler to recheck exactly those apps (`crawl.yml` with the `only`
input), which runs the same gh_releases/gh_collect/merge_versions/publish path the full
cycle uses, including the SHA-256 check and the page regeneration.

Usage:
    python3 crawler/release_watch.py [--dry-run] [--limit N]

Environment:
    GITHUB_TOKEN        a token for this repository (the workflow's own token is fine: the
                        stored ETags belong to it, and 304s are free)
    GITHUB_REPOSITORY   owner/repo, to dispatch the crawl
    KANZ_CONFIG, KANZ_STATE  same overrides the crawler accepts
"""
import calendar
import concurrent.futures
import json
import os
import sys
import threading
import time
import urllib.error
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
import crawl  # noqa: E402  - the crawler itself: same config, same state, same asset rules

CFG = crawl.CFG
W = CFG.get("release_watch") or {}
TOKEN = os.environ.get("GITHUB_TOKEN", "")
REPO = os.environ.get("GITHUB_REPOSITORY", "")
UA = "kanz-release-watch/1.0 (+https://github.com)"
SITE = "https://kanz-store.pages.dev"

WORKERS = int(W.get("workers", 8))
PER_SECOND = float(W.get("requests_per_second", 15))
MINUTES = float(W.get("minutes", 12))
PER_RUN = int(W.get("per_run", 0) or 0)          # 0 = every GitHub app, each run
MAX_IDS = int(W.get("max_ids_per_dispatch", 800))
MAX_REQ = int(W.get("max_requests_per_run", 2500))
RESERVE = int(W.get("reserve_requests", 2000))
MIN_GAP = float(W.get("min_minutes_between_publishes", 30))
INTERVAL = float(W.get("interval_minutes", 15))

ARGS = sys.argv[1:]
DRY = "--dry-run" in ARGS or str(os.environ.get("DRY_RUN", "")).lower() in ("1", "true", "yes")
if "--limit" in ARGS:
    PER_RUN = int(ARGS[ARGS.index("--limit") + 1])

START = time.time()
stop = threading.Event()
stats = {"checked": 0, "not_modified": 0, "unchanged": 0, "changed": 0, "gone": 0, "errors": 0}
lock = threading.Lock()


def log(*a):
    print(*a, file=sys.stderr, flush=True)


class Rate:
    """one shared budget for the whole pool: at most PER_SECOND requests a second, whatever
    the number of workers. Conditional polling is cheap for GitHub, but a catalog-sized pass
    should still look like one polite client, not a burst."""

    def __init__(self, per_second):
        self.gap = 1.0 / max(0.1, per_second)
        self.next = time.monotonic()
        self.mu = threading.Lock()

    def take(self):
        with self.mu:
            now = time.monotonic()
            wait = self.next - now
            self.next = max(now, self.next) + self.gap
        if wait > 0:
            time.sleep(wait)


RATE = Rate(PER_SECOND)
remaining = [None]      # last x-ratelimit-remaining GitHub reported


def get(url, headers=None, method="GET", body=None):
    h = {"Accept": "application/vnd.github+json", "User-Agent": UA}
    if TOKEN:
        h["Authorization"] = "Bearer " + TOKEN
    if headers:
        h.update(headers)
    data = json.dumps(body).encode() if body is not None else None
    if data is not None:
        h["Content-Type"] = "application/json"
    req = urllib.request.Request(url, headers=h, method=method, data=data)
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            raw = r.read()
            left = r.headers.get("x-ratelimit-remaining")
            if left is not None:
                try:
                    remaining[0] = int(left)
                except ValueError:
                    pass
            return r.status, r.headers.get("ETag"), (json.loads(raw) if raw else None)
    except urllib.error.HTTPError as e:
        left = e.headers.get("x-ratelimit-remaining")
        if left is not None:
            try:
                remaining[0] = int(left)
            except ValueError:
                pass
        return e.code, e.headers.get("ETag"), None
    except Exception:
        return 0, None, None          # timeout, DNS, reset: one app, not the pass


def newest_pairs(releases, trusted):
    """the (tag, file) pairs GitHub is offering right now, and their sha256 when the API
    states one. The same asset rules the crawler applies: apk_ok(), no drafts."""
    out = {}
    for r in releases or []:
        if r.get("draft"):
            continue
        tag = r.get("tag_name") or r.get("name") or "?"
        for a in r.get("assets", []):
            if not crawl.apk_ok(a.get("name", ""), a.get("size"), trusted):
                continue
            dg = (a.get("digest") or "")
            sha = dg[7:].lower() if dg.startswith("sha256:") else None
            out[(tag, a["name"])] = sha
    return out


def needs_update(app, releases):
    """True when GitHub has a release the catalog does not carry. Compares (tag, file) pairs,
    and the sha when the release states one, so a re-uploaded asset is caught too. Never
    downloads an APK: the targeted crawl does the hashing when the asset has no digest."""
    trusted = app["id"].split("/")[0] in CFG["trusted_owners_allow_no_license"]
    have = {(v.get("tag"), v.get("file")): (v.get("sha") or "") for v in app.get("versions") or []}
    for key, sha in newest_pairs(releases, trusted).items():
        if key not in have:
            return True
        if sha and have[key] and sha != have[key]:
            return True
    return False


def check(app):
    """one conditional request. 304 = unchanged, and free."""
    if stop.is_set():
        return None
    RATE.take()
    st, etag, rels = get("https://api.github.com/repos/%s/releases?per_page=50" % app["id"],
                         {"If-None-Match": app["etag"]} if app.get("etag") else None)
    with lock:
        stats["checked"] += 1
    if st == 304:
        with lock:
            stats["not_modified"] += 1
        return None
    if st in (404, 451):
        with lock:
            stats["gone"] += 1
        return app["id"]          # the repo is gone: let the crawl mark it, as a cycle would
    if st == 200 and isinstance(rels, list):
        if needs_update(app, rels):
            with lock:
                stats["changed"] += 1
            return app["id"]
        with lock:
            stats["unchanged"] += 1
        return None
    with lock:
        stats["errors"] += 1
    if st in (403, 429):
        # either the primary limit or a secondary one: stop the pass instead of retrying into it
        if remaining[0] is not None and remaining[0] > 200:
            log("HTTP %s with %s requests left: backing off, ending this pass" % (st, remaining[0]))
        else:
            log("HTTP %s: rate limited, ending this pass" % st)
        stop.set()
    elif st == 0:
        log("network error on %s" % app["id"])
    return None


def slice_of(apps, step):
    """which apps this pass looks at: a slice of `step` apps, chosen by the clock so that
    consecutive passes tile the catalog without any cursor being stored anywhere. A pass that
    ends early (the time budget, the request budget) still leaves the next one starting at a
    different place instead of retrying the same first page of the alphabet for ever."""
    if not apps:
        return apps
    step = max(1, min(step, len(apps)))
    slot = int(time.time() // max(60.0, INTERVAL * 60))
    off = (slot * step) % len(apps)
    return (apps[off:] + apps[:off])[:step]


def last_publish_age_minutes():
    """how long ago the catalog was published, from the published meta.json. None if it
    could not be read."""
    for url in (SITE + "/meta.json",
                "https://raw.githubusercontent.com/%s/main/docs/meta.json" % REPO):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": UA}), timeout=30) as r:
                meta = json.load(r)
            gen = calendar.timegm(time.strptime(meta["gen"], "%Y-%m-%dT%H:%M:%SZ"))
            return max(0.0, (time.time() - gen) / 60.0), meta
        except Exception as e:
            log("could not read %s (%s: %s)" % (url, type(e).__name__, str(e)[:120]))
    return None, None


def crawl_runs():
    """how many crawl runs are queued or running: a dispatch while two are already waiting
    would only build a queue."""
    if not REPO:
        return None
    st, _, d = get("https://api.github.com/repos/%s/actions/workflows/crawl.yml/runs?per_page=20" % REPO)
    if st != 200 or not isinstance(d, dict):
        return None
    return sum(1 for r in d.get("workflow_runs", [])
               if r.get("status") in ("queued", "in_progress", "waiting", "pending"))


def dispatch(ids):
    if DRY:
        log("dry run: would dispatch crawl.yml with %d ids" % len(ids))
        return True
    st, _, d = get("https://api.github.com/repos/%s/actions/workflows/crawl.yml/dispatches" % REPO,
                   method="POST", body={"ref": "main", "inputs": {"only": ",".join(ids)}})
    if st in (204, 201, 200):
        log("dispatched crawl.yml for %d apps" % len(ids))
        return True
    log("dispatch failed: HTTP %s %s" % (st, json.dumps(d)[:200] if d else ""))
    return False


def rate_headroom():
    """requests left in this hour's bucket. The crawler draws from the same bucket, so a pass
    must know what it may spend instead of running until the limit stops it."""
    st, _, d = get("https://api.github.com/rate_limit")
    try:
        return int(((d or {}).get("resources") or {}).get("core", {}).get("remaining"))
    except (TypeError, ValueError):
        return None


def main():
    # A publish is what makes a new release visible, and every publish adds the catalog and
    # delta files (~24 MB) to the repository's history, so publishes are spaced by
    # min_minutes_between_publishes. The pass itself runs on the same clock: sweeping when a
    # publish could not happen yet would only spend requests, so it waits until the next pass
    # could actually publish.
    age, meta = last_publish_age_minutes()
    if age is not None and age < MIN_GAP:
        log("the catalog was published %.0f min ago (rev %s): next pass once it is %g min old"
            % (age, meta.get("rev"), MIN_GAP))
        return 0

    head = rate_headroom()
    budget = MAX_REQ if head is None else max(0, min(MAX_REQ, head - RESERVE))
    if budget < 200:
        log("%s requests left this hour and %d are kept for the crawler: no pass now"
            % ("an unknown number of" if head is None else head, RESERVE))
        return 0

    S = crawl.load_state()
    apps = [a for a in S["apps"].values() if a.get("host") == "github"]
    apps.sort(key=lambda a: a["id"])
    todo = slice_of(apps, PER_RUN or budget)
    log("release watch: %d GitHub apps in the catalog, %d in this pass (%d requests left, %d kept for the crawler), %d workers, %g req/s, %.0f min budget"
        % (len(apps), len(todo), head if head is not None else -1, RESERVE, WORKERS, PER_SECOND, MINUTES))

    found = []
    deadline = START + MINUTES * 60
    with concurrent.futures.ThreadPoolExecutor(max_workers=WORKERS) as pool:
        futures = {pool.submit(check, a): a for a in todo}
        for fut in concurrent.futures.as_completed(futures):
            if time.time() > deadline or stats["checked"] >= budget:
                stop.set()
            try:
                hit = fut.result()
            except Exception as e:            # never let one app end the pass
                log("check failed for %s: %s" % (futures[fut]["id"], repr(e)[:160]))
                continue
            if hit:
                found.append(hit)
            if remaining[0] is not None and remaining[0] < RESERVE:
                log("only %d requests left this hour, %d are the crawler's: ending the pass"
                    % (remaining[0], RESERVE))
                stop.set()
            if stop.is_set():
                for f in futures:
                    f.cancel()

    found.sort()
    log("pass done in %.0fs: %d checked (%d not modified, %d unchanged, %d with a release the catalog lacks, %d gone, %d errors)%s"
        % (time.time() - START, stats["checked"], stats["not_modified"], stats["unchanged"], stats["changed"],
           stats["gone"], stats["errors"], "" if remaining[0] is None else ", %d requests left" % remaining[0]))
    if found:
        log("first: " + ", ".join(found[:15]) + (" ..." if len(found) > 15 else ""))
    if not found:
        return 0
    if stop.is_set() and stats["changed"] == 0:
        return 0                                # we stopped early and learned nothing

    age, meta = last_publish_age_minutes()
    if age is not None and age < MIN_GAP:
        log("the catalog was published %.0f min ago (rev %s): waiting, next pass will pick these up"
            % (age, meta.get("rev")))
        return 0
    busy = crawl_runs()
    if busy is not None and busy >= 2:
        log("%d crawl runs already queued or running: not adding another" % busy)
        return 0
    ids = found[:MAX_IDS]
    if len(found) > len(ids):
        log("%d apps found, dispatching the first %d: the rest stay visible to the next pass"
            % (len(found), len(ids)))
    return 0 if dispatch(ids) else 1


if __name__ == "__main__":
    sys.exit(main())

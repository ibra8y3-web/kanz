"""Rebuild the generated catalog files (docs/catalog.json.gz, docs/delta.json.gz, docs/meta.json)
from data/state.json.

Why this exists: a cycle pushes with `git pull --rebase -X ours`, and for a binary file that
conflicted, a rebase keeps the upstream copy. data/state.json is only ever written by this
crawler, so it survives the rebase, but docs/catalog.json.gz can end up as main's older copy —
the published catalog then lags behind the state the cycle just produced. Running this after a
successful rebase puts the catalog back in line with the state before the push.

It never changes the rev: publish(S, False) regenerates the files with the rev already in state.
"""
import json
import crawl

S = crawl.load_state()
meta = crawl.publish(S, False)
crawl.save_state(S)
print(json.dumps(meta))

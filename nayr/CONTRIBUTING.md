# Contributing

1. Every engine change comes with a unit test; every optical change comes with a
   round-trip or optical test that runs on a real rendered image.
2. No number in a document without a run that produced it. Put raw output in
   `benchmarks/reports/` and reference the file.
3. Nothing is marked implemented until it is implemented and tested; add it to
   `docs/engineering/known-issues.md` instead.
4. The protocol and the visual format are versioned separately. A change to
   either needs a version bump and new test vectors.
5. No third-party crate enters the encoding, decoding, vision or recovery path
   without a licence entry in DEPENDENCIES.md and a stated reason.

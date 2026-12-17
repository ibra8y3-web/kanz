# Compatibility policy

1. **Major version** changes only for an incompatible wire change. A receiver
   that sees an unknown major rejects the frame (`UNSUPPORTED_VERSION`).
2. **Minor version** adds compatible features. A receiver accepts a higher minor
   and ignores what it does not understand, except where the feature changes how
   the body must be interpreted (flags 1..3), in which case it refuses to deliver
   the content.
3. **Error codes** are stable and never renumbered.
4. **Profiles** are versioned with the registry (`id`, `version`). A profile's
   parameters, once published with a version, never change; a change means a new
   version, and the decoder refuses an unknown combination.
5. **Test vectors** in `visual-spec/test-vectors/` are the reference for
   independent implementations. `protocol-validator --check` fails when this
   implementation drifts from them.
6. **Unknown structure is refused**, never interpreted by guessing.

Verified in `tests/nayr-tests/tests/compatibility.rs`.

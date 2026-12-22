# cargo-dep-info bake pitfalls (nested Wawona / registry crates)

Short agent learn for `scripts/cargo-dep-info.mjs` and `scripts/app.mjs`.
Commit `39e4a3751` fixed host-dev bakes that failed on proc-macro2-class units.

## unitDepInfo must not skip build-script `.d` files

Registry and workspace crates often emit rustc unit dep-info under
`build/<pkg>-<hash>/out/` with hashed stems (`proc_macro2-<hash>.d`), not only
beside the uplifted product at the profile root.

`unitDepInfo` must:

- Try dep candidates beside the product, under `deps/` with hash prefixes, and
  inside `custom-build` unit directories (build-script stem with `-` / `_`).
- Match multi-line rustc dep rules, not only the first `output: deps` line.
- Resolve source roots with `depWorkspaces` when `EXACT_APP_DIR` nests an app
  under a workspace (inputs recorded against multiple `Cargo.toml` roots).

Symptom without fix: `no matching rustc unit` or wrong incremental rebuild
during `bun host/apple/build.mjs` / `cargoBakeInputs` for proc-macro2 and peers.

## readBuildScriptStdout race

Cargo can emit `build-script-executed` before stdout is visible on disk.
Stable layout: `<unit>/output`. Some layouts: `<unit>/run/stdout`.

Do not `readFileSync` a single hard-coded path immediately after the message.
Use `readBuildScriptStdout(outDir)` (retry with short `Atomics.wait` backoff).

Symptom without fix: intermittent `build script stdout missing` when recording
`cargoBakeInputs` env paths from build-script output.

## Related closed issues

- `issues/closed/20261125-keptproducts-misses-nightly-cargo-s-two-level-build-script.md`
  (both stdout layouts; same family as `buildScriptStdoutPaths`).
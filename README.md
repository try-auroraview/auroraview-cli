# AuroraView CLI and packaging

Independent workspace for `auroraview-cli`, `auroraview-pack` and
`auroraview-protect`, extracted with Git history from AuroraView according to
RFC 0020. Runtime Core baseline: `08a18735741cd83d8e23d522a78e2c70a67d7b97`.

The WebView runtime, desktop plugins, assets and telemetry remain external,
pinned Git dependencies. No checkout of the Core repository is required.
`PROVENANCE.json` records the extraction baseline; `migration/commit-map.txt`
maps original commits to the retained history. Zero hashes mark pruned commits.

```powershell
vx just build
vx just test
vx just lint
vx just check-runtime
vx just pack --runtime path/to/auroraview-cli.exe --config auroraview.pack.toml
vx just build-runtime
```

The console packager takes an explicit native runtime. It does not create a
window or depend on a DCC host. Standalone Python bundles include the interpreter,
application code and installed dependencies. The target Windows machine needs
WebView2 but does not need a Python installation or development tools.

For a self-contained HTML/JavaScript application, no Python is bundled:

```powershell
vx just pack --runtime path/to/auroraview-cli.exe --frontend examples/static_client/index.html --output static-notes
```

Use `--frontend path/to/dist` for a built frontend containing `index.html` and
relative assets. See `docs/packaging-boundary.md`, `examples/static_client/`
and `examples/standalone_client/` for the build contract and runnable clients.

Add simple custom logic and styling without a Python backend:

```powershell
vx just pack --runtime path/to/auroraview-cli.exe --config examples/custom_client/auroraview.pack.toml
vx just verify-static-clients
```

Manifest `[inject].js` and `.css` paths resolve relative to the manifest.
`--inject-js` and `--inject-css` accept paths relative to the current directory
and override the corresponding manifest injection. The generated client embeds
the source text and needs none of those files alongside its executable.

`self-update` reads releases from this repository using `auroraview-cli-vX.Y.Z`
tags and the existing `auroraview-cli-X.Y.Z-<platform>` archive names. It never
replaces the independent client with a Core repository release. This PR does
not publish a release; until one exists, update checks report no release found.

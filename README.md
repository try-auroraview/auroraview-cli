# AuroraView CLI and packaging

Independent workspace for `auroraview-cli`, `auroraview-pack` and
`auroraview-protect`, extracted with Git history from AuroraView according to
RFC 0020. Core baseline: `a8592461848b69c12edd5b5d7460af968b51b422`.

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

`self-update` reads releases from this repository using `auroraview-cli-vX.Y.Z`
tags and the existing `auroraview-cli-X.Y.Z-<platform>` archive names. It never
replaces the independent client with a Core repository release. This PR does
not publish a release; until one exists, update checks report no release found.

# Custom logic without a Python backend

From the repository root:

```powershell
vx just build-runtime
vx just pack --runtime target/release/auroraview-cli.exe --config examples/custom_client/auroraview.pack.toml
```

Ship the generated `price-calculator.exe`. WebView2 is the only runtime
prerequisite on Windows. HTML, the startup JavaScript, and styling are embedded.
No Python, Node, server or sibling source files are needed.

`logic.js` exposes a small business API before the HTML script runs. `theme.css`
is applied by the native client. Keep DOM work in frontend scripts or wait for
`DOMContentLoaded` in injected code. For a built Vue/React site with relative
assets, change `[frontend].path` to its directory containing `index.html` and
use relative base paths and hash routing.

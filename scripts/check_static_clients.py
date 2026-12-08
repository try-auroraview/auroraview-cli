"""Build and run standalone HTML clients without Python or Node on their PATH.

Requires Windows and the WebView2 Runtime. Only the generated executable is
copied to each launch directory. The actual WebView writes the result through
the native filesystem plugin, then closes through the window API.
"""

import argparse
import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

RUNNER = r"""
async function verify() {
  const result = {ok: false};
  try {
    const values = await test();
    Object.assign(result, values, {ok: true});
  } catch (error) {
    result.error = String(error.stack || error);
  }
  document.querySelector('#result').textContent = JSON.stringify(result);
  await window.auroraview.call('plugin:fs|write_file', {
    path: './result.json', contents: JSON.stringify(result), append: false
  });
  await window.auroraview.call('window.close');
}
function start() {
  if (window.auroraview) verify();
  else window.addEventListener('auroraviewready', verify, {once: true});
}
if (document.readyState === 'loading') {
  document.addEventListener('DOMContentLoaded', start, {once: true});
} else {
  start();
}
"""


def write(path, content):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(content, encoding="utf-8")


def page(script, external=False):
    source = (
        '<script type="module" src="./app.js"></script>'
        if external
        else "<script>" + script + RUNNER + "</script>"
    )
    return (
        '<!doctype html><html><head><meta charset="utf-8">'
        "<title>Standalone acceptance</title>"
        + ('<link rel="stylesheet" href="./style.css">' if external else "")
        + '</head><body><h1>Standalone acceptance</h1><output id="result">Loading</output>'
        + source
        + "</body></html>"
    )


def run_client(executable, directory):
    directory.mkdir()
    client = directory / executable.name
    shutil.copy2(str(executable), str(client))
    if list(directory.iterdir()) != [client]:
        raise RuntimeError("Launch directory must contain only the executable")
    environment = os.environ.copy()
    for key in (
        "PYTHONPATH",
        "PYTHONHOME",
        "VIRTUAL_ENV",
        "CONDA_PREFIX",
        "NODE_PATH",
        "NODE_OPTIONS",
        "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
    ):
        environment.pop(key, None)
    environment["PATH"] = str(Path(environment["SYSTEMROOT"]) / "System32")
    environment["LOCALAPPDATA"] = str(directory / "profile")
    environment["AURORAVIEW_OFFLINE"] = "1"
    environment["UV_OFFLINE"] = "true"
    environment["AURORAVIEW_GALLERY_RUST_TELEMETRY_DISABLED"] = "1"
    environment["RUST_LOG"] = "auroraview_cli=debug"
    try:
        completed = subprocess.run(
            [str(client)],
            cwd=str(directory),
            env=environment,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            encoding="utf-8",
            errors="replace",
            timeout=60,
        )
    except subprocess.TimeoutExpired as error:
        output = error.output or ""
        if isinstance(output, bytes):
            output = output.decode("utf-8", errors="replace")
        raise RuntimeError(
            "WebView did not report and close: "
            + executable.name
            + "\n"
            + output[-12000:]
        ) from error
    receipt = directory / "result.json"
    if completed.returncode or not receipt.is_file():
        raise RuntimeError(
            "Client failed: {}\n{}".format(completed.returncode, completed.stdout)
        )
    result = json.loads(receipt.read_text(encoding="utf-8"))
    if not result.get("ok"):
        raise RuntimeError("WebView assertion failed: " + repr(result))
    print(json.dumps({"client": executable.stem, "result": result}), flush=True)


def check(packager, runtime):
    if os.name != "nt":
        raise RuntimeError("Native standalone acceptance currently requires Windows")
    with tempfile.TemporaryDirectory(prefix="av-static-") as temp:
        root = Path(temp)
        project = root / "project with spaces"
        site = project / "dist"
        output = root / "output"
        single = project / "single 100%.html"
        write(
            single,
            page("""
async function test() {
  localStorage.setItem('standalone-answer', '42');
  if (localStorage.getItem('standalone-answer') !== '42') throw Error('storage');
  return {answer: 42, source: location.pathname};
}
"""),
        )
        write(site / "index.html", page("", external=True))
        write(site / "style.css", "body { --asset-loaded: yes; }")
        write(site / "values 100%.json", '{"answer":42}')
        write(
            site / "app.js",
            """
import {adjust} from './logic.js';
async function test() {
  const response = await fetch('./' + encodeURIComponent('values 100%.json'));
  if (!response.ok) throw Error('Encoded asset returned HTTP ' + response.status);
  const value = await response.json();
  if (adjust(value.answer) !== 43) throw Error('relative module or encoded asset');
  if (getComputedStyle(document.body).getPropertyValue('--asset-loaded').trim() !== 'yes') {
    throw Error('relative CSS');
  }
  const mode = window.customMode;
  if (!mode || mode.adjust(20) !== 42) throw Error('injected logic');
  const style = getComputedStyle(document.body);
  if (style.getPropertyValue('--injected').trim() !== 'yes') throw Error('injected CSS');
  if (!style.getPropertyValue('--literal').includes('${notJavaScript}')) {
    throw Error('CSS interpolation was evaluated');
  }
  if (mode.kind === 'manifest' && !window.inlineReady) throw Error('inline order');
  if (mode.kind === 'override' && window.inlineReady) throw Error('CLI override');
  return {answer: mode.adjust(20), kind: mode.kind, source: location.pathname};
}
"""
            + RUNNER,
        )
        write(
            site / "logic.js", "export function adjust(value) { return value + 1; }\n"
        )
        write(
            project / "custom.js",
            "window.customMode = {kind: 'manifest', adjust: n => n * 2 + 2};",
        )
        write(
            project / "override.js",
            "window.customMode = {kind: 'override', adjust: n => n + 22};",
        )
        write(
            project / "custom.css",
            'body { --injected: yes; --literal: "${notJavaScript}`"; }',
        )
        manifest = project / "auroraview.pack.toml"
        write(
            manifest,
            """[package]
name = "manifest"
[frontend]
path = "dist"
[inject]
js = "custom.js"
css = "custom.css"
js_code = "window.inlineReady = window.customMode.kind === 'manifest';"
css_code = "body { --inline-css: yes; }"
""",
        )

        def pack(name, args):
            command = [
                str(packager),
                "--runtime",
                str(runtime),
                "--output",
                name,
                "--output-dir",
                str(output),
            ] + [str(arg) for arg in args]
            completed = subprocess.run(
                command,
                cwd=str(root),
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                universal_newlines=True,
                timeout=120,
            )
            if completed.returncode:
                raise RuntimeError("Packaging failed: " + completed.stdout)
            executable = output / (name + ".exe")
            run_client(executable, root / ("isolated-" + name))
            return executable

        pack("single", ["--frontend", single])
        pack(
            "directory",
            [
                "--frontend",
                site,
                "--inject-js",
                project / "override.js",
                "--inject-css",
                project / "custom.css",
            ],
        )
        pack("manifest", ["--config", manifest])
        executable = pack(
            "override", ["--config", manifest, "--inject-js", project / "override.js"]
        )
        previous = executable.read_bytes()
        failed = subprocess.run(
            [
                str(packager),
                "--runtime",
                str(runtime),
                "--config",
                str(manifest),
                "--output",
                "override",
                "--output-dir",
                str(output),
                "--inject-js",
                str(root / "missing.js"),
            ],
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            universal_newlines=True,
            timeout=120,
        )
        if (
            not failed.returncode
            or "Cannot read injected JavaScript" not in failed.stdout
        ):
            raise RuntimeError("Missing injection was not rejected: " + failed.stdout)
        if executable.read_bytes() != previous:
            raise RuntimeError(
                "A failed package operation modified the previous client"
            )
        print(
            "Static clients: 4 native runs and failed-build preservation passed",
            flush=True,
        )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("packager", type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("runtime", type=lambda value: Path(value).resolve(strict=True))
    options = parser.parse_args()
    check(options.packager, options.runtime)

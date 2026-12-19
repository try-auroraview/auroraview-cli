//! The packer consumes an explicit runtime without mutating it or leaking build paths.

use std::fs;
use std::sync::Arc;

use auroraview_pack::{
    OverlayData, OverlayReader, OverlayWriter, PackConfig, PackContext, PackManager, PackOutput,
    PackResult, PackTarget, PluginRegistry, TargetPacker,
};
use rstest::rstest;

struct RuntimeProbe;

impl TargetPacker for RuntimeProbe {
    fn target(&self) -> PackTarget {
        PackTarget::current()
    }
    fn is_available(&self) -> bool {
        true
    }
    fn required_tools(&self) -> Vec<&'static str> {
        Vec::new()
    }
    fn check_tools(&self) -> PackResult<()> {
        Ok(())
    }
    fn pack(&self, context: &mut PackContext) -> PackResult<PackOutput> {
        let runtime = context
            .runtime_executable
            .as_ref()
            .expect("explicit runtime");
        assert!(runtime.is_absolute());
        assert!(!serde_json::to_string(&context.config)
            .unwrap()
            .contains(&runtime.to_string_lossy().to_string()));
        Ok(PackOutput::new(runtime.clone(), "probe", context.target))
    }
}

#[rstest]
fn supplied_runtime_reaches_the_target_without_entering_overlay_config() {
    let temp = tempfile::tempdir().unwrap();
    let runtime = temp.path().join("runtime.exe");
    fs::write(&runtime, b"test runtime without overlay").unwrap();
    let mut registry = PluginRegistry::new();
    registry.register_target_packer(Arc::new(RuntimeProbe));
    let output = PackManager::with_registry(registry)
        .with_runtime(&runtime)
        .pack(&PackConfig::url("https://example.com"))
        .unwrap();
    assert_eq!(output.executable, runtime.canonicalize().unwrap());
}

#[rstest]
#[case("missing")]
#[case("directory")]
#[case("packed")]
fn invalid_runtime_is_rejected_before_target_execution(#[case] kind: &str) {
    let temp = tempfile::tempdir().unwrap();
    let runtime = temp.path().join("runtime.exe");
    match kind {
        "directory" => fs::create_dir(&runtime).unwrap(),
        "packed" => {
            fs::write(&runtime, b"native runtime base").unwrap();
            let overlay = OverlayData::new(PackConfig::url("https://example.com"));
            OverlayWriter::write(&runtime, &overlay).unwrap();
        }
        _ => {}
    }
    let error = PackManager::new()
        .with_runtime(runtime)
        .pack(&PackConfig::url("https://example.com"))
        .unwrap_err();
    assert!(error.to_string().contains("runtime"));
}

#[rstest]
fn output_cannot_overwrite_its_runtime() {
    let temp = tempfile::tempdir().unwrap();
    let filename = if cfg!(windows) {
        "client.exe"
    } else {
        "client"
    };
    let runtime = temp.path().join(filename);
    let original = b"native runtime base";
    fs::write(&runtime, original).unwrap();
    let config = PackConfig::url("https://example.com")
        .with_output("client")
        .with_output_dir(temp.path());
    let error = PackManager::new()
        .with_runtime(&runtime)
        .pack(&config)
        .unwrap_err();
    assert!(error.to_string().contains("must differ"));
    assert_eq!(fs::read(runtime).unwrap(), original);
}

#[cfg(feature = "cli")]
#[rstest]
fn independent_tool_requires_a_client_runtime() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_auroraview-pack"))
        .args(["--url", "https://example.com"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--runtime"));
}

#[cfg(feature = "cli")]
#[rstest]
fn independent_tool_embeds_frontend_using_supplied_runtime() {
    let temp = tempfile::tempdir().unwrap();
    let frontend = temp.path().join("site");
    fs::create_dir(&frontend).unwrap();
    fs::write(frontend.join("index.html"), "<h1>Independent client</h1>").unwrap();
    // A real PE executable allows Windows resources to be applied by the packer.
    let runtime = std::env::current_exe().unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_auroraview-pack"))
        .arg("--runtime")
        .arg(&runtime)
        .arg("--frontend")
        .arg(&frontend)
        .arg("--output-dir")
        .arg(temp.path().join("out"))
        .args(["--output", "client"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let filename = if cfg!(windows) {
        "client.exe"
    } else {
        "client"
    };
    let packed = temp.path().join("out").join(filename);
    let overlay = OverlayReader::read(&packed).unwrap().unwrap();
    assert_eq!(
        overlay
            .assets
            .iter()
            .find(|(path, _)| path == "index.html")
            .map(|(_, bytes)| bytes)
            .unwrap(),
        b"<h1>Independent client</h1>"
    );
    assert!(!OverlayReader::has_overlay(&runtime).unwrap());
}

#[rstest]
fn failed_build_preserves_previous_client_and_removes_staging_file() {
    let temp = tempfile::tempdir().unwrap();
    let filename = if cfg!(windows) {
        "client.exe"
    } else {
        "client"
    };
    let output = temp.path().join(filename);
    fs::write(&output, b"previous client").unwrap();
    let runtime = std::env::current_exe().unwrap();
    let config = PackConfig::frontend(temp.path().join("missing-frontend"))
        .with_output("client")
        .with_output_dir(temp.path());
    assert!(PackManager::new()
        .with_runtime(runtime)
        .pack(&config)
        .is_err());
    assert_eq!(fs::read(output).unwrap(), b"previous client");
    assert!(!fs::read_dir(temp.path()).unwrap().any(|entry| entry
        .unwrap()
        .file_name()
        .to_string_lossy()
        .starts_with(".auroraview-")));
}

#[rstest]
#[case("page.html")]
#[case("page.HTM")]
fn static_html_has_no_python_runtime(#[case] entry: &str) {
    let temp = tempfile::tempdir().unwrap();
    let html = temp.path().join(entry);
    let source = b"<button onclick=\"this.textContent=Number(this.textContent)+1\">0</button>";
    fs::write(&html, source).unwrap();
    let output = PackManager::new()
        .with_runtime(std::env::current_exe().unwrap())
        .pack(
            &PackConfig::frontend(&html)
                .with_output("static-client")
                .with_output_dir(temp.path()),
        )
        .unwrap();
    let overlay = OverlayReader::read(&output.executable).unwrap().unwrap();
    assert_eq!(output.asset_count, 1);
    assert_eq!(output.python_file_count, 0);
    assert!(matches!(
        overlay.config.mode,
        auroraview_pack::PackMode::Frontend { .. }
    ));
    assert_eq!(
        overlay.assets,
        vec![("index.html".to_string(), source.to_vec())]
    );
}

#[rstest]
#[case("missing-index")]
#[case("not-html")]
fn invalid_static_entry_leaves_no_executable(#[case] kind: &str) {
    let temp = tempfile::tempdir().unwrap();
    let frontend = temp.path().join("source");
    if kind == "missing-index" {
        fs::create_dir(&frontend).unwrap();
        fs::write(frontend.join("app.js"), "console.log('ok')").unwrap();
    } else {
        fs::write(&frontend, "not HTML").unwrap();
    }
    let config = PackConfig::frontend(frontend)
        .with_output("invalid")
        .with_output_dir(temp.path().join("out"));
    assert!(PackManager::new()
        .with_runtime(std::env::current_exe().unwrap())
        .pack(&config)
        .is_err());
    assert!(!temp.path().join("out").exists());
}

#[cfg(feature = "extension-bundling")]
#[rstest]
fn bundles_local_extension_in_the_client_overlay() {
    let temp = tempfile::tempdir().unwrap();
    let extension = temp.path().join("notes");
    fs::create_dir(&extension).unwrap();
    let manifest = br#"{"manifest_version":3,"name":"Notes","version":"1.0"}"#;
    fs::write(extension.join("manifest.json"), manifest).unwrap();
    let mut config = PackConfig::url("https://example.com")
        .with_output("client")
        .with_output_dir(temp.path());
    config.extensions.bundle = true;
    config.extensions.local.push(extension);

    let result = PackManager::new()
        .with_runtime(std::env::current_exe().unwrap())
        .pack(&config)
        .unwrap();
    let overlay = OverlayReader::read(&result.executable).unwrap().unwrap();
    assert!(overlay.assets.contains(&(
        "extensions/notes/manifest.json".to_string(),
        manifest.to_vec(),
    )));
}

#[cfg(not(feature = "extension-bundling"))]
#[rstest]
#[case(false)]
#[case(true)]
fn runtime_extensions_do_not_require_pack_time_collection(#[case] bundle: bool) {
    let temp = tempfile::tempdir().unwrap();
    let mut config = PackConfig::url("https://example.com")
        .with_output("client")
        .with_output_dir(temp.path());
    config.extensions.enabled = true;
    config.extensions.bundle = bundle;
    if !bundle {
        config.extensions.local.push(temp.path().join("unused"));
    }
    let output = PackManager::new()
        .with_runtime(std::env::current_exe().unwrap())
        .pack(&config)
        .unwrap();
    let overlay = OverlayReader::read(&output.executable).unwrap().unwrap();
    assert!(overlay.config.extensions.enabled);
    assert_eq!(overlay.config.extensions.bundle, bundle);
    assert!(overlay.assets.is_empty());
}

#[cfg(not(feature = "extension-bundling"))]
#[rstest]
fn rejects_extension_sources_added_by_hooks_before_target_dispatch() {
    use auroraview_pack::{PackHook, PackPlugin};
    struct AddExtension;
    impl PackPlugin for AddExtension {
        fn name(&self) -> &'static str {
            "add-extension"
        }
        fn hooks(&self) -> Vec<PackHook> {
            vec![PackHook::BeforeTarget]
        }
        fn on_hook(&self, _: PackHook, ctx: &mut PackContext) -> PackResult<()> {
            ctx.extensions.push("notes".into());
            Ok(())
        }
    }
    let temp = tempfile::tempdir().unwrap();
    let mut registry = PluginRegistry::new();
    registry.register_target_packer(Arc::new(RuntimeProbe));
    registry.register_plugin(Arc::new(AddExtension));
    let error = PackManager::with_registry(registry)
        .with_runtime(std::env::current_exe().unwrap())
        .pack(&PackConfig::url("https://example.com").with_output_dir(temp.path()))
        .unwrap_err();
    assert!(error.to_string().contains("extension-bundling"));
}

#[cfg(not(feature = "extension-bundling"))]
#[rstest]
#[case(r#"local = ["notes"]"#, PackTarget::current())]
#[case(
    r#"remote = [{ id = "notes", url = "https://example.invalid/notes.zip" }]"#,
    PackTarget::current()
)]
#[case(r#"local = ["notes"]"#, PackTarget::Android)]
fn requested_extension_requires_bundler_before_replacing_client(
    #[case] sources: &str,
    #[case] target: PackTarget,
) {
    let temp = tempfile::tempdir().unwrap();
    let name = format!("client{}", std::env::consts::EXE_SUFFIX);
    let output = temp.path().join(&name);
    fs::write(&output, b"previous client").unwrap();
    let manifest = auroraview_pack::Manifest::parse(&format!(
        r#"
[package]
name = "client"
title = "Client"
[frontend]
url = "https://example.com"
[extensions]
bundle = true
{sources}
"#
    ))
    .unwrap();
    let config = PackConfig::from_manifest(&manifest, temp.path())
        .unwrap()
        .with_output_dir(temp.path());

    let error = PackManager::new()
        .with_runtime(std::env::current_exe().unwrap())
        .pack_for_target(&config, target)
        .unwrap_err();
    assert!(error.to_string().contains("extension-bundling"));
    assert_eq!(fs::read(output).unwrap(), b"previous client");
}

use std::fs;
use std::path::Path;
use std::sync::Arc;

use auroraview_pack::{
    InjectionFiles, Manifest, PackConfig, PackContext, PackHook, PackManager, PackOutput,
    PackPlugin, PackResult, PackTarget, PluginRegistry, TargetPacker,
};
use rstest::rstest;

#[rstest]
fn manifest_files_are_relative_to_the_manifest_and_embedded_as_text() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("logic.js"), "window.value = 42;").unwrap();
    fs::write(root.path().join("theme.css"), "body { color: green; }").unwrap();
    let manifest = Manifest::parse(
        r#"
[package]
name = "test"
[frontend]
path = "dist"
[inject]
js = "logic.js"
css = "theme.css"
js_code = "window.ready = true;"
"#,
    )
    .unwrap();
    let mut config = PackConfig::from_manifest(&manifest, root.path()).unwrap();
    assert_eq!(config.inject_files.js, Some(root.path().join("logic.js")));
    config.resolve_injection_files().unwrap();
    assert_eq!(
        config.inject_js.as_deref(),
        Some("window.value = 42;\nwindow.ready = true;")
    );
    assert_eq!(config.inject_css.as_deref(), Some("body { color: green; }"));
    let wire = serde_json::to_string(&config).unwrap();
    assert!(!wire.contains("logic.js"));
    assert!(!wire.contains("inject_files"));
    config.resolve_injection_files().unwrap();
    assert_eq!(
        config.inject_js.as_deref(),
        Some("window.value = 42;\nwindow.ready = true;")
    );
}

#[rstest]
#[case(false)]
#[case(true)]
fn unreadable_injection_never_discards_existing_inline_code(#[case] invalid_utf8: bool) {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("logic.js");
    if invalid_utf8 {
        fs::write(&source, [0xff]).unwrap();
    }
    let mut config = PackConfig::frontend(root.path());
    config.inject_js = Some("existing".into());
    config.inject_files.js = Some(source);
    assert!(config.resolve_injection_files().is_err());
    assert_eq!(config.inject_js.as_deref(), Some("existing"));
}

struct GenerateInjection(std::path::PathBuf);
impl PackPlugin for GenerateInjection {
    fn name(&self) -> &'static str {
        "test-generator"
    }
    fn version(&self) -> &'static str {
        "1"
    }
    fn hooks(&self) -> Vec<PackHook> {
        vec![PackHook::BeforeTarget]
    }
    fn on_hook(&self, _: PackHook, _: &mut PackContext) -> PackResult<()> {
        fs::write(&self.0, "window.generated = true;")?;
        Ok(())
    }
}

struct Probe;
impl TargetPacker for Probe {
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
        assert_eq!(
            context.config.inject_js.as_deref(),
            Some("window.generated = true;")
        );
        Ok(PackOutput::new(
            Path::new("probe").into(),
            "test",
            context.target,
        ))
    }
}

#[rstest]
fn generated_injection_is_loaded_after_build_hooks() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("generated.js");
    let mut config = PackConfig::frontend(root.path());
    config.inject_files = InjectionFiles {
        js: Some(source.clone()),
        css: None,
    };
    let mut registry = PluginRegistry::new();
    registry.register_target_packer(Arc::new(Probe));
    registry.register_plugin(Arc::new(GenerateInjection(source)));
    PackManager::with_registry(registry).pack(&config).unwrap();
}

#[cfg(feature = "cli")]
#[rstest]
fn cli_injection_replaces_manifest_content_in_the_written_overlay() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("index.html"), "<h1>Client</h1>").unwrap();
    fs::write(root.path().join("override.js"), "window.override = true;").unwrap();
    fs::write(root.path().join("theme.css"), "body { color: blue; }").unwrap();
    fs::write(
        root.path().join("auroraview.pack.toml"),
        r#"
[package]
name = "client"
[frontend]
path = "index.html"
[inject]
js = "missing-manifest.js"
js_code = "must_not_run();"
css = "theme.css"
"#,
    )
    .unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_auroraview-pack"))
        .current_dir(root.path())
        .arg("--runtime")
        .arg(std::env::current_exe().unwrap())
        .args([
            "--config",
            "auroraview.pack.toml",
            "--inject-js",
            "override.js",
        ])
        .args(["--output-dir", "out"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let name = if cfg!(windows) {
        "client.exe"
    } else {
        "client"
    };
    let overlay = auroraview_pack::OverlayReader::read(&root.path().join("out").join(name))
        .unwrap()
        .unwrap();
    assert_eq!(
        overlay.config.inject_js.as_deref(),
        Some("window.override = true;")
    );
    assert_eq!(
        overlay.config.inject_css.as_deref(),
        Some("body { color: blue; }")
    );
    assert!(!overlay.config.mode.has_python());
}

#[rstest]
fn missing_injection_preserves_the_previous_executable() {
    let root = tempfile::tempdir().unwrap();
    let name = if cfg!(windows) {
        "client.exe"
    } else {
        "client"
    };
    fs::write(root.path().join(name), b"previous client").unwrap();
    let mut config = PackConfig::frontend(root.path())
        .with_output("client")
        .with_output_dir(root.path());
    config.inject_files.css = Some(root.path().join("missing.css"));
    assert!(PackManager::new()
        .with_runtime(std::env::current_exe().unwrap())
        .pack(&config)
        .is_err());
    assert_eq!(
        fs::read(root.path().join(name)).unwrap(),
        b"previous client"
    );
}

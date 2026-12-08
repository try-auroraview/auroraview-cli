//! Resolve build inputs into self-contained runtime initialization code.

use std::path::Path;

use crate::{PackConfig, PackError, PackResult};

fn resolve(path: Option<&Path>, inline: Option<&str>, kind: &str) -> PackResult<Option<String>> {
    let Some(path) = path else {
        return Ok(inline.map(str::to_owned));
    };
    let mut source = std::fs::read_to_string(path).map_err(|error| {
        PackError::Config(format!(
            "Cannot read injected {kind} file {}: {error}",
            path.display()
        ))
    })?;
    if let Some(inline) = inline.filter(|value| !value.is_empty()) {
        source.push('\n');
        source.push_str(inline);
    }
    Ok(Some(source))
}

impl PackConfig {
    /// Load UTF-8 injection files after build hooks have generated their outputs.
    /// File code precedes inline code. Only source text is serialized at runtime.
    pub fn resolve_injection_files(&mut self) -> PackResult<()> {
        let js = resolve(
            self.inject_files.js.as_deref(),
            self.inject_js.as_deref(),
            "JavaScript",
        )?;
        let css = resolve(
            self.inject_files.css.as_deref(),
            self.inject_css.as_deref(),
            "CSS",
        )?;
        self.inject_js = js;
        self.inject_css = css;
        self.inject_files = Default::default();
        Ok(())
    }
}

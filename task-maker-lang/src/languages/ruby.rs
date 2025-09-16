use std::path::{Path, PathBuf};

use regex::Regex;
use task_maker_dag::{ExecutionCommand, ExecutionLimits};

use crate::language::Language;
use crate::languages::find_dependencies;
use crate::Dependency;

/// The Ruby language (interpreted).
#[derive(Debug)]
pub struct LanguageRuby;

impl LanguageRuby {
    pub fn new() -> LanguageRuby {
        LanguageRuby
    }
}

impl Language for LanguageRuby {
    fn name(&self) -> &'static str {
        "Ruby"
    }

    fn extensions(&self) -> Vec<&'static str> {
        vec!["rb"]
    }

    fn need_compilation(&self) -> bool {
        false
    }

    fn inline_comment_prefix(&self) -> Option<&'static str> {
        Some("#")
    }

    fn runtime_command(&self, _path: &Path, _write_to: Option<&Path>) -> ExecutionCommand {
        // Use the system Ruby interpreter inside the sandbox.
        ExecutionCommand::system("ruby")
    }

    fn runtime_args(
        &self,
        path: &Path,
        write_to: Option<&Path>,
        mut args: Vec<String>,
    ) -> Vec<String> {
        // Pass the script path as argv[0] (mirrors JS/Python style here).
        args.push(
            self.executable_name(path, write_to)
                .to_string_lossy()
                .to_string(),
        );
        args
    }

    fn runtime_dependencies(&self, path: &Path) -> Vec<Dependency> {
        find_ruby_deps(path)
    }

    fn custom_limits(&self, limits: &mut ExecutionLimits) {
        // Ruby (like JS/Python) may fork/spawn helpers; allow it by default.
        limits.allow_multiprocess();
    }
}

/// Recursively collect local Ruby dependencies using a conservative parser.
fn find_ruby_deps(path: &Path) -> Vec<Dependency> {
    find_dependencies(path, extract_imports)
}

/// Very conservative `require` extractor:
///   - supports:  require "foo", require 'foo', require "dir/foo"
///   - appends ".rb" if missing
///   - does NOT chase gems / $LOAD_PATH; only copies files that actually
///     exist next to the entrypoint (checked by `find_dependencies`).
fn extract_imports(path: &Path) -> Vec<(PathBuf, PathBuf)> {
    lazy_static! {
        static ref RE: Regex =
            Regex::new(r#"(?m)^\s*require\s+["']([^"']+)["']"#).expect("Invalid regex");
    }
    let content = match std::fs::read_to_string(path) {
        Ok(c) => c,
        Err(_) => return vec![],
    };

    let mut out = Vec::new();
    for cap in RE.captures_iter(&content) {
        let mut spec = cap[1].to_string();
        if !spec.ends_with(".rb") {
            spec.push_str(".rb");
        }
        let p = PathBuf::from(spec);
        out.push((p.clone(), p));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::write;
    use speculoos::prelude::*;

    #[test]
    fn detect_ext() {
        let lang = LanguageRuby::new();
        assert_that(&lang.extensions()).contains(&"rb");
    }

    #[test]
    fn deps_simple_require() {
        let tmp = tempfile::TempDir::new().unwrap();
        let main = tmp.path().join("main.rb");
        let foo  = tmp.path().join("foo.rb");
        write(&main, r#"require "foo""#).unwrap();
        write(&foo,  "puts :ok").unwrap();

        let deps = find_ruby_deps(&main);
        assert_that(&deps).has_length(1);
        assert_that(&deps[0].local_path).is_equal_to(foo);
        assert_that(&deps[0].sandbox_path).is_equal_to(PathBuf::from("foo.rb"));
    }
}

//! be3's rules over its Rust files, on the fixes every project's Rust files get
//! (projects/monorepo/crates/be-tool-fix-rust): beui's rules, the two cores' API, the styled layer's,
//! hash order, `view!` formatting; and what writes each crate's schema.lock and projects/be3/interfaces.lock.

mod beui_rules;
mod core_api;
mod hash_order;
mod schema_locks;
mod styled_api;
mod views;

use be_tool_fix_rust::{Rules, TestTargets};
use ra_ap_syntax::SourceFile;
use std::error::Error;
use std::path::Path;

pub(crate) use be_tool_fix_rust::{
    collect_rust_files, crate_directories, parse, relative, syntax_range, text, use_leaves,
};
pub use views::format_views;

/// be3's rules (the crate's documentation).
pub struct Be3Rules;

impl Rules for Be3Rules {
    fn violations(&self, tree: &SourceFile, source: &str, relative: &str) -> Vec<String> {
        let relative = &relative.replace('\\', "/");
        let mut violations = beui_rules::beui_violations(tree, source, relative);
        violations.extend(core_api::core_api_violations(tree, source, relative));
        violations.extend(styled_api::styled_api_violations(tree, source, relative));
        violations.extend(hash_order::hash_order_violations(tree, source, relative));
        violations
    }

    fn test_targets(&self, crate_name: &str) -> TestTargets {
        match crate_name {
            // Those with `app_tests()` in their BUCK file: their tests run as a guest.
            "be-sdk" | "be-sdk-beui" | "be-tool-paint-review" => TestTargets {
                wasm: true,
                cfgs: &["be_guest"],
            },
            // Those with an `html-test` in theirs.
            "beui" | "beui-view" => TestTargets {
                wasm: false,
                cfgs: &["beui_html"],
            },
            _ => TestTargets::default(),
        }
    }

    fn format(&self, source: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
        format_views(source)
    }
}

/// The fixes of the Rust files under `root` with be3's rules; with `check`, failing if anything
/// needs fixing rather than fixing it.
pub fn fix_repository(root: &Path, check: bool) -> Result<(), Box<dyn Error>> {
    be_tool_fix_rust::fix_repository(root, check, &Be3Rules)
}

/// Rewrites every be3 crate's `schema.lock` and `projects/be3/interfaces.lock` under `root` from
/// the `Schema` types and interfaces in the source (be-wasm-schema-lock), and nothing else: the
/// interfaces are numbered over every crate, which a package's own fix does not see.
pub fn fix_locks(root: &Path) -> Result<(), Box<dyn Error>> {
    schema_locks::write(root)?;
    schema_locks::write_interfaces(root)
}

#[cfg(test)]
mod tests;

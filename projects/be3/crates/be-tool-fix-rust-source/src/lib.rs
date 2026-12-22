//! be3's rules over its Rust files, on the fixes every project's Rust files get
//! (projects/monorepo/crates/be-tool-fix-rust): beui's rules, the two cores' API, the styled layer's, hash order,
//! `view!` formatting, and each crate's schema.lock and projects/be3/interfaces.lock.

mod beui_rules;
mod core_api;
mod hash_order;
mod schema_locks;
mod styled_api;
mod views;

use be_tool_fix_rust::Rules;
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

    fn format(&self, source: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
        format_views(source)
    }

    fn stale(&self, root: &Path) -> Result<Vec<String>, Box<dyn Error>> {
        schema_locks::stale(root)
    }

    fn write(&self, root: &Path) -> Result<(), Box<dyn Error>> {
        schema_locks::write(root)
    }
}

/// The fixes of the Rust files under `root` with be3's rules; with `check`, failing if anything
/// needs fixing rather than fixing it.
pub fn fix_repository(root: &Path, check: bool) -> Result<(), Box<dyn Error>> {
    be_tool_fix_rust::fix_repository(root, check, &Be3Rules)
}

/// Rewrites `root`'s `projects/be3/interfaces.lock` from every `#[interface]` in the Rust files
/// under it (be-wasm-schema-lock), alone: a package's fix sees its own crate, and this one every
/// crate's Rust files. With `check`, fails if it is not what they make it.
pub fn fix_interfaces(root: &Path, check: bool) -> Result<(), Box<dyn Error>> {
    match check {
        true => match schema_locks::interfaces_stale(root)? {
            Some(stale) => Err(format!("Rust source fixes required:\n{stale}").into()),
            None => Ok(()),
        },
        false => schema_locks::write_interfaces(root),
    }
}

#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

fn temporary_directory() -> PathBuf {
    let sequence = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("fix-rust-{}-{sequence}", std::process::id()))
}

fn fix(root: &std::path::Path, check: bool) -> Result<(), Box<dyn std::error::Error>> {
    crate::fix_repository(root, check, &crate::NoRules)
}

mod fix_repository_accepts_tagged_unsafe;
mod fix_repository_check_reports_without_changes;
mod fix_repository_does_not_rewrite_compliant_repository;
mod fix_repository_enforces_rust_layout;
mod fix_repository_keeps_a_public_test_module_declared_once;
mod fix_repository_keeps_multiline_attributes_with_their_test_modules;
mod fix_repository_merges_imports_without_repeating_them;
mod fix_repository_removes_test_path_attributes;
mod fix_repository_reports_tests_no_target_compiles;
mod fix_repository_reports_unsafe_tag_problems;
mod fix_repository_rewrites_a_split_test_files_imports_for_its_parent;
mod fix_repository_skips_compile_fail_cases_and_third_party_overlays;
mod fix_repository_skips_hidden_directories;
mod fix_repository_sorts_test_modules;
mod unsafe_sites_reads_unparseable_source;
mod unsafe_sites_resolves_the_nearest_tag;

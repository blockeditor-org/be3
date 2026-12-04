use crate::{packages, pdfium};

#[test]
fn the_sysroot_and_pdfium_lists_name_their_files() {
    let sha = "c".repeat(64);
    let list = format!(
        "packages = {{\n    \"amd64\": [\n        (\"dpkg\", \"https://snapshot.ubuntu.com/dpkg.deb\", \"{sha}\", 12),\n    ],\n}}\n"
    );
    let found = packages(&list).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(
        (found[0].size, found[0].url.as_deref()),
        (12, Some("https://snapshot.ubuntu.com/dpkg.deb"))
    );
    let sources = format!(
        "repositories = {{\n    \"\": {{\n        \"archive\": \"https://github.com/a/b/archive/1.tar.gz\",\n        \"commit\": \"1\",\n        \"sha256\": \"{sha}\",\n        \"size_bytes\": 34,\n    }},\n}}\n"
    );
    let found = pdfium(&sources).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(
        (found[0].sha256.as_str(), found[0].size),
        (sha.as_str(), 34)
    );
}

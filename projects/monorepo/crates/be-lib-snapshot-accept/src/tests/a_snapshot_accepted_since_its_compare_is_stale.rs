use super::*;

#[test]
fn a_snapshot_accepted_since_its_compare_is_stale() {
    let root = std::env::temp_dir().join(format!("snapshot-accept-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let (package, out) = (root.join("crate"), root.join("out"));
    for directory in [
        package.join("snapshots"),
        out.join("changed"),
        out.join("used"),
    ] {
        fs::create_dir_all(directory).unwrap();
    }
    // Compared with the accepted snapshot the checkout still holds.
    fs::write(package.join("snapshots/same.paint"), b"old").unwrap();
    fs::write(out.join("used/same.paint"), be_lib_sha256::sha256(b"old")).unwrap();
    fs::write(out.join("changed/same.paint"), b"new").unwrap();
    fs::write(out.join("changed/same.paint.why"), b"pixels differ\n").unwrap();
    // New, compared with nothing, and still not there.
    fs::write(out.join("used/new.paint"), be_lib_sha256::sha256(b"")).unwrap();
    fs::write(out.join("changed/new.paint"), b"made").unwrap();
    // Edited in the checkout after the test compared it.
    fs::write(package.join("snapshots/edited.paint"), b"edited").unwrap();
    fs::write(out.join("used/edited.paint"), be_lib_sha256::sha256(b"old")).unwrap();
    fs::write(out.join("changed/edited.paint"), b"made").unwrap();

    let accepted = accept(&package, &out);
    assert_eq!(accepted.stale, [package.join("snapshots/edited.paint")]);
    let names: Vec<_> = accepted
        .changed
        .iter()
        .map(|changed| changed.to.clone())
        .collect();
    assert_eq!(
        names,
        [
            package.join("snapshots/new.paint"),
            package.join("snapshots/same.paint")
        ]
    );
    assert_eq!(accepted.changed[1].why, "pixels differ");
    for changed in &accepted.changed {
        changed.write().unwrap();
    }
    assert_eq!(
        fs::read(package.join("snapshots/same.paint")).unwrap(),
        b"new"
    );
    assert_eq!(
        fs::read(package.join("snapshots/new.paint")).unwrap(),
        b"made"
    );
    assert_eq!(
        fs::read(package.join("snapshots/edited.paint")).unwrap(),
        b"edited"
    );
    let _ = fs::remove_dir_all(&root);
}

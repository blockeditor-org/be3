use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The block stack's, compiled while the root is loaded. One with a memory of its own is held to a
/// limit only its load knows, so it is loaded as if nothing were ahead of it.
#[test]
fn a_module_compiled_ahead_is_read_once_and_loaded_once() {
    let imports = guest("");
    let own = imports
        .replace(r#"(import "env" "memory" (memory 1 4))"#, "")
        .replace("(data (i32.const 0)", "(memory 1 4) (data (i32.const 0)");
    assert_ne!(own, imports);
    for (name, text, reads) in [("imports", imports, 1), ("own", own, 2)] {
        let bytes = wat::parse_str(text).unwrap();
        let read = Arc::new(AtomicUsize::new(0));
        let reading = Arc::clone(&read);
        let open = move |named: &str| {
            assert_eq!(named, name);
            reading.fetch_add(1, Ordering::SeqCst);
            Ok(Stored::Bytes(bytes.clone()))
        };
        ahead::start(name, open.clone()).unwrap();
        ahead::start(name, open.clone()).unwrap();
        host().load_from(name, &open).unwrap();
        assert_eq!(read.load(Ordering::SeqCst), reads, "{name}");
        host().load_from(name, &open).unwrap();
        assert_eq!(
            read.load(Ordering::SeqCst),
            reads + 1,
            "{name}: for one load"
        );
    }
}

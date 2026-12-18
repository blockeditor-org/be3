use super::*;

const SHELF: &str = r#"
    #[be_wasm_ops::interface(package = "be3:test")]
    pub mod shelf {
        pub trait Shelf {
            async fn cover(title: String) -> Vec<u8>;
        }
        #[resource]
        pub trait OpenBook {
            #[constructor]
            fn new(title: String);
            async fn read(&self, at: u32) -> Option<String>;
        }
    }
"#;

const DESK: &str = r#"
    #[be_wasm_ops::interface(package = "be3:other")]
    pub mod desk {
        pub trait Desk {
            async fn lamp(on: bool);
        }
    }
"#;

fn interfaces_of(files: &[(&str, &str)]) -> Vec<Interface> {
    let sources: Vec<Source> = files
        .iter()
        .map(|(path, text)| Source { path, text })
        .collect();
    interfaces_in(&sources).unwrap()
}

/// An interface's methods are numbered in its crate's lockfile as a struct's fields are, a
/// resource's as `resource.method`, and each method's arguments are a struct of their own.
/// Every interface of the repository is numbered in one lockfile of its own
/// (`INTERFACES_FILE`), by package and name, so interfaces of two crates never share an id;
/// a removed one is retired so its id is never given again. A method's id is its interface's
/// above sixteen bits of its own.
#[test]
fn an_interface_is_numbered_and_its_id_never_given_again() {
    let shelf_crate = lock_of(&[("a.rs", SHELF)], &Lock::default()).unwrap();
    let desk_crate = lock_of(&[("b.rs", DESK)], &Lock::default()).unwrap();
    assert_eq!(
        ids(&shelf_crate, "shelf"),
        [
            (1, "cover".into(), false),
            (2, "open_book.new".into(), false),
            (3, "open_book.read".into(), false)
        ]
    );
    assert_eq!(
        ids(&shelf_crate, "ShelfOpenBookReadArgs"),
        [(1, "at".into(), false)]
    );
    assert!(
        !shelf_crate.types.contains_key(INTERFACES),
        "a crate's lockfile numbers no interfaces"
    );

    // Two crates' interfaces, each its crate's first, numbered apart.
    let both = interfaces_of(&[("a/src/lib.rs", SHELF), ("b/src/lib.rs", DESK)]);
    let interfaces = update_interfaces(&both, &Lock::default()).unwrap();
    assert_eq!(
        ids(&interfaces, INTERFACES),
        [
            (1, "be3:other/desk".into(), false),
            (2, "be3:test/shelf".into(), false)
        ]
    );
    assert_eq!(
        Lock::parse(&interfaces.to_interfaces_text()).unwrap(),
        interfaces
    );
    let shelf = &both[0];
    let desk = &both[1];
    let shelf_ids = interface_ids(&interfaces, &shelf_crate, shelf).unwrap();
    let desk_ids = interface_ids(&interfaces, &desk_crate, desk).unwrap();
    assert_eq!(shelf_ids, [2 << 16 | 1, 2 << 16 | 2, 2 << 16 | 3]);
    assert_eq!(desk_ids, [1 << 16 | 1]);
    assert!(shelf_ids.iter().all(|id| !desk_ids.contains(id)));

    // Not numbered yet: a provisional id no numbered interface has, its methods numbered
    // as its crate's lockfile numbers them.
    let provisional = interface_ids(&Lock::default(), &shelf_crate, shelf).unwrap();
    assert!(
        provisional.iter().all(|id| id >> 16 >= PROVISIONAL),
        "{provisional:x?}"
    );
    assert_eq!(
        provisional.iter().map(|id| id & 0xffff).collect::<Vec<_>>(),
        [1, 2, 3]
    );
    let named_like_the_entry = interface_of(
        &syn::parse_str(&SHELF.replace("pub mod shelf", "pub mod interfaces")).unwrap(),
    )
    .unwrap();
    assert!(interface_ids(&interfaces, &shelf_crate, &named_like_the_entry).is_err());
    // An id at or above the provisional ids is refused, rather than overlapping them or
    // wrapping past sixteen bits.
    let mut too_high = interfaces.clone();
    let entry = too_high.types.get_mut(INTERFACES).unwrap();
    for member in &mut entry.members {
        if member.name == "be3:test/shelf" {
            member.id = PROVISIONAL;
        }
    }
    assert!(interface_ids(&too_high, &shelf_crate, shelf).is_err());

    // The desk removed and a drawer added: the desk's id is retired, never given again.
    let again = interfaces_of(&[
        ("a/src/lib.rs", SHELF),
        ("c/src/lib.rs", &SHELF.replace("shelf", "drawer")),
    ]);
    let interfaces = update_interfaces(&again, &interfaces).unwrap();
    assert_eq!(
        ids(&interfaces, INTERFACES),
        [
            (1, "be3:other/desk".into(), true),
            (2, "be3:test/shelf".into(), false),
            (3, "be3:test/drawer".into(), false)
        ]
    );
    let twice = interfaces_of(&[("a/src/lib.rs", SHELF), ("c/src/lib.rs", SHELF)]);
    assert!(
        update_interfaces(&twice, &interfaces).is_err(),
        "one name in the repository"
    );
}

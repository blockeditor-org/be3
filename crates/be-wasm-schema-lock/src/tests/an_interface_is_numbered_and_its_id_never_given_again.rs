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
    #[be_wasm_ops::interface(package = "be3:test")]
    pub mod desk {
        pub trait Desk {
            async fn lamp(on: bool);
        }
    }
"#;

/// An interface's methods are numbered as a struct's fields are, a resource's as
/// `resource.method`; each method's arguments are a struct of their own; and the crate's
/// interfaces are numbered too, a removed one retired so its id is never given again. A
/// method's id is its interface's above sixteen bits of its own.
#[test]
fn an_interface_is_numbered_and_its_id_never_given_again() {
    let both = lock_of(&[("a.rs", SHELF), ("b.rs", DESK)], &Lock::default()).unwrap();
    assert_eq!(
        ids(&both, "shelf"),
        [
            (1, "cover".into(), false),
            (2, "open_book.new".into(), false),
            (3, "open_book.read".into(), false)
        ]
    );
    assert_eq!(ids(&both, "ShelfOpenBookReadArgs"), [(1, "at".into(), false)]);
    assert_eq!(
        ids(&both, INTERFACES),
        [(1, "shelf".into(), false), (2, "desk".into(), false)]
    );
    assert_eq!(Lock::parse(&both.to_text()).unwrap(), both);

    let file = syn::parse_file(SHELF).unwrap();
    let syn::Item::Mod(module) = &file.items[0] else {
        panic!("a module");
    };
    let shelf = interface_of(module).unwrap();
    assert_eq!(
        interface_ids(&both, &shelf).unwrap(),
        [1 << 16 | 1, 1 << 16 | 2, 1 << 16 | 3]
    );
    // Not numbered yet: a provisional id no numbered interface has, its methods numbered
    // as the lockfile will number them.
    let provisional = interface_ids(&Lock::default(), &shelf).unwrap();
    assert!(provisional.iter().all(|id| id >> 16 >= PROVISIONAL), "{provisional:x?}");
    assert_eq!(
        provisional.iter().map(|id| id & 0xffff).collect::<Vec<_>>(),
        [1, 2, 3]
    );
    let named_like_the_entry = interface_of(
        &syn::parse_str(&SHELF.replace("pub mod shelf", "pub mod interfaces")).unwrap(),
    )
    .unwrap();
    assert!(interface_ids(&both, &named_like_the_entry).is_err());
    // A lockfile id at or above the provisional ids is refused, rather than overlapping them
    // or wrapping past sixteen bits.
    let mut too_high = both.clone();
    too_high.types.get_mut(INTERFACES).unwrap().members[0].id = PROVISIONAL;
    assert!(interface_ids(&too_high, &shelf).is_err());

    let desk_alone = lock_of(&[("b.rs", DESK)], &both).unwrap();
    assert_eq!(
        ids(&desk_alone, INTERFACES),
        [(1, "shelf".into(), true), (2, "desk".into(), false)]
    );
    let again = lock_of(&[("b.rs", DESK), ("c.rs", &SHELF.replace("shelf", "drawer"))], &desk_alone).unwrap();
    assert_eq!(ids(&again, INTERFACES)[2], (3, "drawer".into(), false));
}

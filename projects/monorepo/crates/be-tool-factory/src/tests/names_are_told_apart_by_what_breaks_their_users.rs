use super::*;

fn differing(before: &str, after: &str) -> Vec<String> {
    let interface = |file: &str| changed::interface([("a.rs", file.to_owned())].into_iter());
    let differing = changed::differing(&interface(before), &interface(after));
    differing.into_iter().collect()
}

#[test]
fn names_are_told_apart_by_what_breaks_their_users() {
    let same = [
        ("pub fn a() -> u32 { 1 }", "/// A.\npub fn a() -> u32 { 2 }"),
        ("fn a() {}", "fn a(b: u32) {}"),
        ("pub(crate) struct A;", "pub(crate) struct A(u32);"),
        ("pub struct A; pub struct B;", "pub struct B; pub struct A;"),
    ];
    for (before, after) in same {
        assert!(differing(before, after).is_empty(), "{after}");
    }

    let moved = [
        ("pub fn a() {}", "pub fn a(b: u32) {}", &["a"][..]),
        ("pub struct A;", "", &["A"]),
        (
            "mod m { pub struct A; }",
            "mod m { pub struct A(u32); }",
            &["A"],
        ),
        (
            "pub mod m { pub struct A; } pub mod n {}",
            "pub mod m {} pub mod n { pub struct A; }",
            &["A"],
        ),
        (
            "impl Add for A { type Output = A; }",
            "impl Add for A { type Output = B; }",
            &["Add"],
        ),
        ("pub use m::A;", "", &["A", "m"]),
        (
            "pub struct A { pub b: u32 }",
            "pub struct A { pub b: u64 }",
            &["A", "b"],
        ),
        ("pub enum A { B }", "pub enum A { B, C }", &["A"]),
        (
            "pub trait A { fn b(&self); }",
            "pub trait A { fn b(&self, c: u32); }",
            &["A", "b"],
        ),
        (
            "impl A { pub fn b(&self) {} }",
            "impl A { pub fn b(&mut self) {} }",
            &["b"],
        ),
        (
            "impl A { pub fn new() -> Self { A } }",
            "impl A { pub fn new(b: u32) -> Self { A } }",
            &["A"],
        ),
    ];
    for (before, after, names) in moved {
        assert_eq!(differing(before, after), names, "{after}");
    }

    let declared =
        |file: &'static str| changed::interface([(file, "pub struct A;".to_owned())].into_iter());
    let moved = changed::differing(&declared("a.rs"), &declared("b.rs"));
    assert_eq!(Vec::from_iter(moved), ["A"]);
}

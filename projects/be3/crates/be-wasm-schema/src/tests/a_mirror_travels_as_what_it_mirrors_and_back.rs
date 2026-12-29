use super::*;

/// A type of another crate, as one this crate stores in a form of its own.
#[derive(Clone, Debug, PartialEq)]
struct Told {
    name: String,
    role: Role,
}

#[derive(Clone, Debug, PartialEq)]
enum Role {
    Guest,
    Member(u32),
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen, mirrors = Told)]
struct KeptTold {
    name: String,
    #[schema(with = KeptRole)]
    role: Role,
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen, grows, mirrors = Role)]
enum KeptRole {
    Guest,
    Member(u32),
}

#[test]
fn a_mirror_travels_as_what_it_mirrors_and_back() {
    for role in [Role::Guest, Role::Member(7)] {
        let told = Told {
            name: "Ada".to_owned(),
            role,
        };
        let kept = <KeptTold as Via<Told>>::to(&told).expect("it is written as its mirror");
        let read = decode::<KeptTold>(&bytes(&kept)).expect("the mirror reads");
        assert_eq!(read.into_value(), Ok(told));
    }
}

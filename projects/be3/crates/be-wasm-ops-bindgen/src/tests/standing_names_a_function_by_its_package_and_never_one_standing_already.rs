use super::*;

const WIT: &str = "
package be3:test@0.1.0;

interface calls {
    ping: async func() -> u32;
    resource count-watch {
        constructor();
        next: async func() -> u32;
    }
}

world test {
    import calls;
}
";

fn standing(names: &[&str]) -> Result<String, String> {
    let mut resolve = Resolve::new();
    let package = resolve.push_str("test.wit", WIT).unwrap();
    let options = Options {
        world: "test".to_owned(),
        standing: names.iter().map(|name| (*name).to_owned()).collect(),
        ..Options::default()
    };
    Generator::generate(options, resolve, package).map(|tokens| tokens.to_string())
}

/// `standing` names a function with its package, so another package's interface of the same
/// name is not matched, and refuses what is no function of the world's and what is standing
/// already, as `#[interface]`'s `#[standing]` does.
#[test]
fn standing_names_a_function_by_its_package_and_never_one_standing_already() {
    let generated = standing(&["be3:test/calls#ping"]).unwrap();
    assert!(
        generated.contains(
            "name : \"be3:test/calls@0.1.0#ping\" , op : :: be_wasm_ops :: OpKind :: Standing"
        ),
        "{generated}"
    );
    let generated = standing(&[]).unwrap();
    assert!(
        generated.contains(
            "name : \"be3:test/calls@0.1.0#ping\" , op : :: be_wasm_ops :: OpKind :: Awaited"
        ),
        "{generated}"
    );
    for unknown in ["calls#ping", "be3:other/calls#ping"] {
        let error = standing(&[unknown]).unwrap_err();
        assert!(
            error.contains("which is no function of the world's"),
            "{error}"
        );
    }
    for already in [
        "be3:test/calls#[constructor]count-watch",
        "be3:test/calls#[method]count-watch.next",
    ] {
        let error = standing(&[already]).unwrap_err();
        assert!(error.contains("which are standing already"), "{error}");
    }
}

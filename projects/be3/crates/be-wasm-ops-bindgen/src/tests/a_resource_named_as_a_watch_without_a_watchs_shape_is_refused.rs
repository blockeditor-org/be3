use super::*;

const WIT: &str = "
package be3:test@0.1.0;

interface calls {
    resource count-watch {
        constructor();
        next: async func() -> u32;
    }
}

world test {
    import calls;
}
";

/// A `*-watch`'s `next` is standing by its name, so a resource named as one must be one: a
/// constructor and a `next` taking nothing and answering once, nothing else.
#[test]
fn a_resource_named_as_a_watch_without_a_watchs_shape_is_refused() {
    for network in [false, true] {
        assert!(generated(WIT, network).is_ok());
        let unwatched = [
            WIT.replace(
                "next: async func() -> u32;",
                "next: async func(since: u32) -> u32;",
            ),
            WIT.replace(
                "next: async func() -> u32;",
                "next: async func() -> u32;\n        reset: async func();",
            ),
            WIT.replace("next: async func() -> u32;", "latest: async func() -> u32;"),
        ];
        for wit in unwatched {
            let error = generated(&wit, network).unwrap_err();
            assert!(
                error.contains("`count-watch` is named as a watch"),
                "{error}"
            );
        }
    }
}

use crate::plan::{Member, cargo_arguments, read_plans};

#[test]
fn plans_pick_crates_by_name_and_examples() {
    let member = |name: &str, examples: bool| Member {
        name: name.to_owned(),
        examples,
    };
    let members = [
        member("app-canvas", true),
        member("app-text", false),
        member("type-bundle", false),
        member("type-text", false),
        member("shim", false),
    ];
    let plans = read_plans(
        r#"[
            {"name": "host", "mode": "test", "triple": "HOST", "programs": true,
             "packages": {"workspace_except": [{"prefix": "app-", "without_examples": true}, "shim"]}},
            {"name": "guest", "mode": "test", "triple": "GUEST", "programs": false,
             "packages": {"only": [{"prefix": "app-"}, {"prefix": "type-", "except": ["type-bundle"]}]}},
            {"name": "shim", "mode": "build", "triple": "SHIM", "programs": true, "lib": true,
             "cargo_rustflags": "--cfg shim", "packages": {"only": ["shim"]}}
        ]"#,
    )
    .unwrap();
    let plan = |name: &str| {
        let plan = plans.iter().find(|plan| plan.name == name).unwrap();
        cargo_arguments(plan, "TRIPLE", &members).join(" ")
    };
    // The host leaves out every app but one with examples, which run there.
    assert_eq!(
        plan("host"),
        "test --target TRIPLE --workspace --exclude app-text --exclude shim --unit-graph -Z unstable-options --locked"
    );
    assert_eq!(
        plan("guest"),
        "test --target TRIPLE -p app-canvas -p app-text -p type-text --unit-graph -Z unstable-options --locked"
    );
    assert_eq!(
        plan("shim"),
        "build --target TRIPLE -p shim --lib --unit-graph -Z unstable-options --locked"
    );
}

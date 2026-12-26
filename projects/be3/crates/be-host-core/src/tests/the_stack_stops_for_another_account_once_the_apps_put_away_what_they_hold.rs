use be_host_stack::instance::CoreStart;

/// What an app still holds goes to the stack, so the stack waits until the root says that its apps
/// put it away, or for a second at most. Until then nothing says that the account was left, which
/// the root would let go of the apps for.
#[test]
fn the_stack_stops_for_another_account_once_the_apps_put_away_what_they_hold() {
    for answers in [true, false] {
        let harness = be_host_testing::Harness::start();
        harness.connect();
        let clock = be_host_stack::running_clock().expect("the stack runs");
        let data = std::env::temp_dir().join(format!("be3-test-core-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&data).expect("a directory");
        let path = data.to_str().expect("a path in text");
        let mut core = crate::instance::InstanceCore::open(path, false).expect("the core opens");
        // No account is signed in, so none runs.
        core.start(CoreStart {
            dev_workspace: None,
            device: Default::default(),
            device_name: String::new(),
            desktop: false,
        });
        let runs = || be_host_stack::running_organization().is_some();
        assert_eq!((core.leaves(), runs()), (1, true));
        assert!(core.view().is_none());
        core.put_away(0);
        assert!(runs(), "an earlier answer is not this one's");

        if answers {
            core.put_away(1);
        } else {
            clock.advance(std::time::Duration::from_secs(1));
            while runs() {
                core.step(&mut |_, _| false);
                std::thread::yield_now();
            }
        }
        assert!(!runs());
        assert!(core.view().is_some());
        assert_eq!(core.leaves(), 1);
        drop(core);
        let _ = std::fs::remove_dir_all(&data);
    }
}

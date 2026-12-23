use super::*;

fn close(host: &mut HostTest) {
    host.key("Enter");
    tap(host, "Button \"Close tab\"");
    host.run(&["settle"]);
}

#[test]
fn scratch_openings_chat_b() {
    let mut bad = Vec::new();
    for seed in [Some(3), Some(4), Some(5)] {
        let mut host = epaper(seed);
        let mut judge = |host: &mut HostTest, name: &str, does: &dyn Fn(&mut HostTest)| {
            let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                host.settles_at_once(&format!("{name} {seed:?}"), |host| does(host));
            }));
            if panicked.is_err() {
                bad.push(format!("{name} {seed:?}"));
            }
        };
        open_add_to_my_files(&mut host);
        judge(&mut host, "more blocks", &|host| tap(host, "#picker.more"));
        host.type_text("Chat");
        judge(&mut host, "new chat", &|host| tap(host, "ListBoxOption \"Chat\""));
        close(&mut host);
        judge(&mut host, "open chat", &|host| tap(host, "TreeItem \"Chat\""));
        host.close();
    }
    assert!(bad.is_empty(), "BAD {bad:?}");
}

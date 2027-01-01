use super::*;

/// The picker's commit of a new block may reach the root before the layout that places what makes
/// it: it keeps until that comes, and the block is made. Under these seeds it comes first.
#[test]
fn a_text_is_made_however_the_calls_between_the_apps_are_held_back() {
    for seed in [1, 6, 10] {
        eprintln!("seed {seed}");
        let setup = Setup {
            run: Run::Parallel,
            schedule: Schedule::Seeded(seed),
            ..Setup::default()
        };
        let mut running = in_host_with(setup, true);
        opened(&mut running);
        for words in [
            &["click", "TreeItem \"My files\" > Button \"New here\""][..],
            &["click", "Button \"Text\""],
            &["wait", "TextInput \"Name\" value=\"Text\" focused"],
        ] {
            running.host.drive(words);
        }
    }
}

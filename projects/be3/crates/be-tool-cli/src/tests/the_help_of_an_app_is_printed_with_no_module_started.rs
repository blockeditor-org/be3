use be_type_example_counter::CounterContent;

use super::*;

/// `be help` prints what each app's manifest says of its commands after `be`'s own, signed in or
/// not, and `be help TARGET` `be`'s verbs for the block and its app's, without the program.
#[tokio::test]
async fn the_help_of_an_app_is_printed_with_no_module_started() {
    let harness = Harness::start().await;
    let owner = Tracker::new(harness.owner().await, sources());
    let (block, settings) =
        shared_with_an_agent(&harness, &owner, CounterContent::CONTENT_TYPE).await;
    let be = deployed::Deployed::start(&harness, &settings).await;
    let block = block.to_string();

    let mut signed_out = be.command(&["help"]);
    signed_out.env_remove("BE3_AGENT_CREDENTIALS");
    let help = tokio::task::spawn_blocking(move || signed_out.output());
    let help = String::from_utf8(help.await.unwrap().unwrap().stdout).unwrap();
    for section in ["Usage: be ", "A database", "A counter:", "A text block:"] {
        assert!(help.contains(section), "{section}: {help}");
    }
    for arguments in [["help", &block], [&block, "help"]] {
        let help = be.run(&arguments, "").await.printed();
        for (section, takes) in [
            ("Any block:", true),
            ("A counter:", true),
            ("A hosted block", true),
            ("A text block:", false),
            ("A terminal block:", false),
        ] {
            assert_eq!(help.contains(section), takes, "{section}: {help}");
        }
    }
    let downloaded = be.take_downloaded();
    for program in ["counter_commands.wasm", "be_root.wasm", "stack.wasm"] {
        assert!(
            !downloaded.iter().any(|read| read == program),
            "{downloaded:?}"
        );
    }
    harness.stop().await;
}

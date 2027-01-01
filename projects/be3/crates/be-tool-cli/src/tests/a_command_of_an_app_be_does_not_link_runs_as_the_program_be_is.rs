use be_type_example_counter::CounterContent;

use super::*;

/// The counter's commands get what was typed after the block as it was typed, and standard input;
/// `be` exits with their code. Running them hosts the counter no more than reading it does, which
/// would add one to it.
#[tokio::test]
async fn a_command_of_an_app_be_does_not_link_runs_as_the_program_be_is() {
    let harness = Harness::start().await;
    let owner = Tracker::new(harness.owner().await, sources());
    let (block, settings) =
        shared_with_an_agent(&harness, &owner, CounterContent::CONTENT_TYPE).await;
    let be = deployed::Deployed::start(&harness, &settings).await;
    let block = block.to_string();

    assert_eq!(be.run(&[&block], "").await.printed(), "0\n");
    assert_eq!(be.run(&[&block, "add", "3"], "").await.printed(), "");
    assert_eq!(be.run(&[&block, "add", "-"], "4\n").await.printed(), "3\n");
    assert_eq!(be.run(&[&block], "").await.printed(), "7\n");

    let said = be
        .run(
            &[&block, "say", "--json", " a  b", "-", "--", "--in"],
            "typed",
        )
        .await;
    assert_eq!(said.printed(), "--json\n a  b\ntyped\n--\n--in\n");

    let refused = be.run(&[&block, "frobnicate"], "").await;
    assert_eq!(refused.code, Some(1), "{refused:?}");
    assert_eq!(
        refused.complained,
        "be: a counter takes add, text, say, exit and panic, not frobnicate\n"
    );
    let left = be.run(&[&block, "exit", "7"], "").await;
    assert_eq!((left.code, left.complained.as_str()), (Some(7), ""));
    harness.stop().await;
}

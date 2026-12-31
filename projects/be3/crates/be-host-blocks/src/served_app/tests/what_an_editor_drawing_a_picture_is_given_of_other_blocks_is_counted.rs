use super::*;

use be_sdk_api::{BlockQuery, network};
use be_type_example_counter::CounterContent;
use be_wasm_stack_api::GivenOf;

/// Its own content, name and head are not of another block, nor is a listing of what its content
/// references while that is nothing: a picture drawn by one given no more is shared with its
/// block's readers. Another block's content is, though it could not be read, and what any other
/// listing says, of none too.
#[test]
fn what_an_editor_drawing_a_picture_is_given_of_other_blocks_is_counted() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let own = made(CounterContent::CONTENT_TYPE);
    let other = made(CounterContent::CONTENT_TYPE);
    let mut editor = Editor::open(own, CounterContent::CONTENT_TYPE);
    let instance = editor.instance;
    let given = |editor: &Editor| -> Option<Vec<GivenOf>> {
        let given = editor.served.given(instance)?;
        Some(given.into_iter().map(|given| given.of).collect())
    };
    assert_eq!(
        given(&editor),
        None,
        "none is counted for one that draws none"
    );
    editor.served.count_given(instance);
    editor.replica(own, CounterContent::CONTENT_TYPE);
    for subject in [
        BlockSubject::Head(own),
        BlockSubject::Blocks(BlockQuery::Block(own)),
        BlockSubject::Blocks(BlockQuery::References(own)),
    ] {
        let told = editor.watch(subject);
        editor.until("what is its own", |_| !told.borrow().is_empty());
    }
    assert_eq!(given(&editor), Some(Vec::new()));

    // What is read from the network says nothing of a block, unlike what is sent there.
    let fetch = |editor: &mut Editor, method: &str| {
        let request = network::Request {
            method: method.to_owned(),
            url: "https://example.com/tile".to_owned(),
            headers: Vec::new(),
            body: Vec::new(),
        };
        let told = editor.ask(|| {
            let fetch = network::guest::Fetch::new(request);
            async move { fetch.response().await }
        });
        editor.until("a response", |_| told.borrow().is_some());
    };
    fetch(&mut editor, "GET");
    assert_eq!(given(&editor), Some(Vec::new()));

    let unreadable = Uuid::new_v4();
    editor.replica(unreadable, CounterContent::CONTENT_TYPE);
    editor.replica(other, CounterContent::CONTENT_TYPE);
    let within = BlockQuery::Children(own);
    let told = editor.watch(BlockSubject::Blocks(within));
    editor.until("what is under it", |_| !told.borrow().is_empty());
    let mut expected = vec![
        GivenOf::Content(unreadable),
        GivenOf::Content(other),
        GivenOf::Listing(be_wasm_ops::encode(&within)),
    ];
    expected.sort();
    assert_eq!(given(&editor), Some(expected.clone()));

    editor.watch(BlockSubject::Members);
    expected.push(GivenOf::Other);
    assert_eq!(given(&editor), Some(expected));

    let mut posting = Editor::open(own, CounterContent::CONTENT_TYPE);
    posting.served.count_given(posting.instance);
    fetch(&mut posting, "POST");
    let of = posting
        .served
        .given(posting.instance)
        .map(|given| given[0].of.clone());
    assert_eq!(of, Some(GivenOf::Other));
}

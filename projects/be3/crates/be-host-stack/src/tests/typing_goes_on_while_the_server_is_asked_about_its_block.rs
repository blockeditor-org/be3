use super::*;

/// What a version, a thumbnail and a file of a block need of the server is read beside the loop: a
/// silent one holds up no edit, of that block either.
#[test]
fn typing_goes_on_while_the_server_is_asked_about_its_block() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let [typed, elsewhere] = [(); 2].map(|()| Uuid::new_v4());
    let kind = CounterContent::CONTENT_TYPE;
    make(typed, kind);
    let mut outside = Outside::open(harness.outside_config(), elsewhere, true);
    outside.add(1);
    ask_for(vec![Query::Block(elsewhere)]);
    wait_until("lists the other block", |shared| {
        shared.graph.get(elsewhere).is_some()
    });
    open(typed, kind);
    add(typed, 1);
    wait_for_count(typed, 1);
    flush_and_send();
    let listed = runtime().block_on(revisions::list(typed));
    let commit = listed.expect("its versions are listed")[0].commit;

    harness.relay().hold_requests(true);
    let mut count = 1;
    let mut types_on = || {
        count += 1;
        add(typed, 1);
        wait_for_count(typed, count);
    };
    let _previewed = revisions::preview(typed, commit);
    types_on();
    let _file = files::plain_file(elsewhere);
    types_on();
    let _restored = revisions::restore(typed, commit);
    types_on();
    flush_while_silent();
    let header = be_block::ThumbnailHeader {
        source: Vec::new(),
        app: "be3.counter".to_owned(),
        light: false,
        width: 2,
        height: 1,
        intrinsic: None,
        empty: false,
    };
    let _kept = thumbnails::keep(typed, header, Vec::new(), b"a picture".to_vec());
    types_on();
}

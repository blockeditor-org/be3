use super::*;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Captions {
    slides: List<Caption>,
}

/// Bo deletes a slide's empty first line, then the slide, and undoes that, which numbers its text
/// afresh. Ann, who had none of it, takes the heading off that line and puts it back, so her mark
/// names a character that is now another one.
#[test]
fn a_mark_put_back_on_text_that_was_renumbered_reaches_a_replica_that_joins() {
    let heading = Seed {
        range: 0..0,
        scope: Scope::Block,
        expand: Expand::After,
        key: Name::new("heading"),
        value: MarkValue::Bool(true),
    };
    let mut server = Document::new(&Captions {
        slides: [Caption {
            words: RichText::new("\nbody", vec![heading]),
        }]
        .into_iter()
        .collect(),
    });
    let slide = server.root().slides[0].id;
    let mut ann = server.clone();
    let words = |document: &Document<Captions>| {
        document
            .rich(slide, Caption::WORDS)
            .expect("the slide is there")
            .clone()
    };

    let line = words(&server).text.delete(0..1).expect("a line is there");
    server.apply(&Caption::WORDS.edit(slide, line).into());
    let remove = Edit::from(Change::remove(slide));
    let put_back = server.step(&remove).expect("it is there").undo();
    server.apply(&remove);
    server.apply(&put_back);

    let mark = words(&ann).marks.marks()[0].id;
    let unmark = Edit::from(Caption::WORDS.unmark(slide, mark));
    let mark_again = ann.step(&unmark).expect("it is marked").undo();
    ann.apply(&unmark);
    server.apply(&unmark);
    server.apply(&mark_again);

    let mut joined = Document::<Captions>::from_bytes(&server.to_bytes()).expect("it loads");
    joined
        .adopt_session_state(&server.session_state())
        .expect("it is the server's own");
    assert_eq!(joined, server);

    let typed = words(&server)
        .text
        .insert(3, 0, b"\n".to_vec())
        .expect("it fits");
    for replica in [&mut server, &mut joined] {
        replica.apply(&Caption::WORDS.edit(slide, typed.clone()).into());
    }
    assert_eq!(words(&joined).seeds(), words(&server).seeds());
}

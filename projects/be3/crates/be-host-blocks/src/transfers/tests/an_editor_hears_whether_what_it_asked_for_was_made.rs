use super::*;

/// Asks whether any of `changes` was made: what it is answered.
fn ask_if_made(
    changes: &[Uuid],
    transfers: &mut Transfers,
    host: &mut Typed,
) -> std::sync::Arc<std::sync::OnceLock<bool>> {
    let answer = std::sync::Arc::<std::sync::OnceLock<_>>::default();
    let told = answer.clone();
    let asked = Changes::Made {
        changes: changes.to_vec(),
        reply: Box::new(move |made| told.set(made).expect("it answers once")),
    };
    transfers.hear(host, EDITOR, asked);
    answer
}

#[test]
fn an_editor_hears_whether_what_it_asked_for_was_made() {
    use be_type_example_counter::CounterContent;
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let [files, plans] = ["Files", "Plans"].map(folder);
    let counter = block_of(CounterContent::CONTENT_TYPE, "Counter", BlockParent::Root);
    let note = block_of(NOTE, "Note", BlockParent::Block(counter));
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let plan = note_in(files, &mut transfers, &mut host);

    let [moved, refused] = [(); 2].map(|()| Uuid::now_v7());
    transfers.queue(&mut host, EDITOR, plan, moving(moved, files, plans));
    let made = ask_if_made(&[moved], &mut transfers, &mut host);
    assert_eq!(made.get(), None, "it is under way");
    step_until(&mut transfers, &mut host, "moved it", str::is_empty);
    assert_eq!(made.get(), Some(&true));

    // Its source lets go of nothing.
    transfers.queue(&mut host, EDITOR, note, moving(refused, counter, plans));
    let made = ask_if_made(&[refused], &mut transfers, &mut host);
    let both = ask_if_made(&[moved, refused], &mut transfers, &mut host);
    step_until(&mut transfers, &mut host, "put it back", str::is_empty);
    assert_eq!((made.get(), both.get()), (Some(&false), Some(&true)));
}

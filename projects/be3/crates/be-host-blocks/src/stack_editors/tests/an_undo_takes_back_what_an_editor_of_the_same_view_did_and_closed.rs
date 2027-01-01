use std::sync::{Arc, OnceLock};

use be_block_graph::BlockParent;
use be_host_stack::instance::Editors as _;
use be_sdk_api::Stepped;

use super::*;
use crate::transfers::{Changes, Redefinition};

/// The editors of one view are pages of one thing to the person: what one did is taken back from
/// another, until the last of them closes. One of another view takes back none of it.
#[test]
fn an_undo_takes_back_what_an_editor_of_the_same_view_did_and_closed() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let [block, key, view, elsewhere] = [(); 4].map(|()| Uuid::new_v4());
    be_host_stack::create(
        block,
        Uuid::from_u128(0xa),
        BlockParent::Root,
        be_block_content::BlockMetadata::named("Plan"),
        None,
        false,
    );
    be_host_stack::wait_until("it is listed, editable", |_| {
        be_host_stack::access(block).can_edit().then_some(())
    });
    let value = |value: &str| Some(value.as_bytes().to_vec());
    let defined = move || {
        be_host_stack::node(block)?
            .metadata
            .defined
            .get(&key)
            .cloned()
    };
    be_host_stack::define(block, vec![(key, value("now"))]);

    let mut editors = StackEditors::default();
    let app: Arc<AppManifest> = Arc::new(app());
    let open = |editors: &mut StackEditors, editor: u64, view: Uuid| {
        let opened = Opened {
            app: Arc::clone(&app),
            editor: Uuid::nil(),
            block: Some(block),
            view: Some(view),
            preview: false,
        };
        editors.opened.insert((7, editor), opened);
        (7, editor)
    };
    let says = |editors: &mut StackEditors, editor, changes| {
        let mut acting = Acting {
            editors,
            showing: None,
        };
        acting.changes(Some(editor), changes);
    };
    let change = Uuid::from_u128(1);
    let undo = |editors: &mut StackEditors, editor| {
        let answer = Arc::<OnceLock<_>>::default();
        let told = answer.clone();
        let step = Changes::Step {
            changes: vec![change],
            undone: true,
            reply: Box::new(move |stepped| told.set(stepped).expect("answered once")),
        };
        says(editors, editor, step);
        let editors = RefCell::new(editors);
        be_host_stack::wait_until("it is answered", |_| {
            editors.borrow_mut().step(None, None);
            answer.get().copied()
        })
    };

    let first = open(&mut editors, 1, view);
    let second = open(&mut editors, 2, view);
    let other = open(&mut editors, 3, elsewhere);
    let was = Redefinition {
        block,
        key,
        was: value("was"),
        now: value("now"),
    };
    says(&mut editors, first, Changes::Defined(change, was.clone()));
    editors.closed(first);
    assert_eq!(undo(&mut editors, other), Stepped::Never);
    assert_eq!(defined(), value("now"));
    assert_eq!(undo(&mut editors, second), Stepped::Made);
    assert_eq!(defined(), value("was"));

    let again = Redefinition {
        was: value("before"),
        now: value("was"),
        ..was
    };
    says(&mut editors, second, Changes::Defined(change, again));
    editors.closed(second);
    let reopened = open(&mut editors, 4, view);
    assert_eq!(undo(&mut editors, reopened), Stepped::Never);
    assert_eq!(defined(), value("was"));
}

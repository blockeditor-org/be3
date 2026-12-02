//! A tree whose children are plain values, not nodes: a chat message's action rows, serialised
//! to JSON. A row keeps its actions by value in a `ChildList`, and what a value shows that can
//! change (a label) is a `Prop` read when the tree is serialised.

use super::*;
use crate::reactive::{Build, KeepAlive, KeptKey, Keyed, ReadSignal};

#[derive(Clone)]
enum Action {
    Button(Prop<String>),
    Row(Rc<RefCell<ChildList<Action>>>),
    /// What a `Kept` shows: the action it holds while the prop does.
    Lent(Rc<Prop<Option<Action>>>),
}

impl Action {
    fn json(&self) -> Option<String> {
        match self {
            Action::Button(label) => Some(format!("{:?}", label.get_untracked())),
            Action::Row(actions) => {
                let actions: Vec<String> =
                    actions.borrow().iter().filter_map(Action::json).collect();
                Some(format!("[{}]", actions.join(",")))
            }
            Action::Lent(shown) => shown.get_untracked().and_then(|shown| shown.json()),
        }
    }
}

impl ChildValue for Action {}

crate::child_type!(Action);

impl SlotChild for Action {
    type Stored = Action;
    type Node = Action;

    fn store(self) -> Action {
        self
    }

    fn node(stored: &Action) -> Action {
        stored.clone()
    }
}

struct RowHost(Weak<RefCell<ChildList<Action>>>);

impl SlotHost<Action> for RowHost {
    fn append(&self, stored: Action) {
        if let Some(actions) = self.0.upgrade() {
            actions.borrow_mut().push(stored);
        }
    }

    fn open(&self) -> SlotId {
        let actions = self
            .0
            .upgrade()
            .expect("a slot opens while its row is built");
        actions.borrow_mut().open()
    }

    fn fill(&self, slot: SlotId, items: Vec<Action>) {
        if let Some(actions) = self.0.upgrade() {
            actions.borrow_mut().fill(slot, items);
        }
    }
}

impl IntoSlotHost<Action> for RowHost {
    fn into_slot_host(self) -> Rc<dyn SlotHost<Action>> {
        Rc::new(self)
    }
}

#[component]
fn Button(label: Prop<String>) -> Action {
    Action::Button(label)
}

#[component]
fn Row(children: Children<Action>) -> Action {
    let actions = Rc::new(RefCell::new(ChildList::default()));
    children.mount(RowHost(Rc::downgrade(&actions)));
    Action::Row(actions)
}

#[component]
fn Kept<K>(key: K, #[prop(children)] content: Build<Action>) -> Action
where
    K: KeptKey,
{
    crate::keep::kept(key.into_any_key(), content, |shown| {
        Action::Lent(Rc::new(shown))
    })
}

#[test]
fn a_value_tree_of_action_rows_serialises_through_show_for_each_keyed_and_keep_alive() {
    let _root = ::beui_reactive::RootScope::new();
    let scope = Scope::new();
    let flagged = create_signal(false);
    let replies = create_signal(vec!["yes", "no"]);
    let picked = create_signal(Some((1_u32, "one")));
    let more = create_signal(true);
    let builds = create_signal(0_u32);
    let message = scope.run(|| {
        view! {
            <KeepAlive>
                <Row>
                    <Button label="open" />
                    <Show value={flagged}>
                        <Button label="unflag" />
                    </Show>
                    <ForEach value={replies}>|reply: &'static str|
                        <Button label={reply.to_owned()} />
                    </ForEach>
                    <Keyed value={picked} fallback=() key={|(id, _): &(u32, &'static str)| *id}>|row: ReadSignal<(u32, &'static str)>|
                        <Button label={create_memo(move || row.get().1.to_owned())} />
                    </Keyed>
                    <Show value={more}>
                        <Kept>|| {
                            builds.update(|builds| *builds += 1);
                            view! {
                                <Row>
                                    <Button label="mute" />
                                </Row>
                            }
                        }</Kept>
                    </Show>
                </Row>
            </KeepAlive>
        }
    });
    let json = || {
        flush();
        message.json().expect("a row always serialises")
    };
    assert_eq!(json(), r#"["open","yes","no","one",["mute"]]"#);

    flagged.set(true);
    replies.set(vec!["no", "maybe"]);
    picked.set(Some((1, "uno")));
    assert_eq!(
        json(),
        r#"["open","unflag","no","maybe","uno",["mute"]]"#,
        "a `Show` fills its place, a `ForEach` follows its items and a `Keyed` row its value"
    );

    more.set(false);
    picked.set(None);
    assert_eq!(json(), r#"["open","unflag","no","maybe"]"#);
    more.set(true);
    assert_eq!(json(), r#"["open","unflag","no","maybe",["mute"]]"#);
    assert_eq!(
        builds.get_untracked(),
        1,
        "a kept value is built once and shown again"
    );
}

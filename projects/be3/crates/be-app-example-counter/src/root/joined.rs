use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{ChannelEvent, Editor, MemberEvent};
use be_type_example_counter::{Counter, CounterContent};

/// The counter as someone who joined it sees it: holding no key of the block, they see the count
/// its host tells them on the block's host channel, and count by asking the host.
#[component]
pub(crate) fn Joined(editor: Editor) -> NodeId {
    let count = create_signal(None::<i64>);
    editor.on_channel(move |event| match event {
        ChannelEvent::Open(_) => {}
        ChannelEvent::Closed => count.set(None),
        ChannelEvent::Said(payload) => {
            if let Ok(told) = payload.try_into() {
                count.set(Some(i64::from_le_bytes(told)));
            }
        }
    });
    let shown = create_memo(move || match count.get() {
        Some(count) => count.to_string(),
        None => "Waiting for someone to host the counter.".to_owned(),
    });
    view! {
        <Page>
            <Text @test_id={"counter.told"}>{shown}</Text>
            <Button
                label="+"
                disabled={move || count.get().is_none()}
                @test_id={"counter.ask"}
                on_click={move || editor.tell_host(Vec::new())}
            />
        </Page>
    }
}

/// The host's side: it tells everyone who joined the count, as they join and as it changes, and
/// adds one for each message of theirs.
pub(crate) fn host(editor: Editor) {
    let counter = editor.block_content::<CounterContent>();
    let count = counter.project(|content| content.root().value());
    let members = Rc::new(RefCell::new(BTreeSet::<u64>::new()));
    let tell = move |member: u64, count: i64| {
        editor.tell_member(member, count.to_le_bytes().to_vec());
    };
    let told = Rc::clone(&members);
    create_effect(move || {
        let count = count.get();
        if counter.ready().is_ok() {
            told.borrow().iter().for_each(|member| tell(*member, count));
        }
    });
    editor.on_member(move |event| match event {
        MemberEvent::Joined(joined) => {
            members.borrow_mut().insert(joined.member);
            if counter.ready().is_ok() {
                tell(joined.member, count.get_untracked());
            }
        }
        MemberEvent::Said(said) => {
            if counter.ready().is_ok() && members.borrow().contains(&said.member) {
                counter.operate(Counter::add(1));
            }
        }
        MemberEvent::Left(member) => {
            members.borrow_mut().remove(&member);
        }
    });
}

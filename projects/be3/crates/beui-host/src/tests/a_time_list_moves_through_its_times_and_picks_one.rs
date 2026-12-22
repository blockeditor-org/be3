use super::*;
use crate::datetime::Time;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::{TimeList, TimeListHandle, TimeOption, TimeOptionHandle};

#[test]
fn a_time_list_moves_through_its_times_and_picks_one() {
    let _root = crate::reactive::RootScope::new();
    let picked = create_signal(Vec::new());
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <ListItem length=200.0>
                    <List spacing=0.0>
                        <ListItem grow=1.0>
                            <TimeList
                                value={Binding::new(Some(Time::new(10, 7)), move |time| picked.update(|picked| picked.push(time)))}
                                step_minutes=30
                                focused=true
                            >|times: TimeListHandle|
                                <List spacing=0.0>
                                    <ForEach value={times.rows}>|row: usize|
                                        <ForEach value={times.times_in(row)}>|time: Time|
                                            <TimeOption time>|handle: TimeOptionHandle|
                                                <Text>{handle.label}</Text>
                                            </TimeOption>
                                        </ForEach>
                                    </ForEach>
                                </List>
                            </TimeList>
                        </ListItem>
                    </List>
                </ListItem>
            </List>
        }
    });
    let mut harness = Harness::sized(document, TALL_VIEWPORT);
    harness.frame(Vec::new());

    harness.key(Key::ArrowUp, Modifiers::NONE);
    harness.key(Key::Enter, Modifiers::NONE);
    harness.key(Key::ArrowDown, Modifiers::NONE);
    harness.key(Key::ArrowDown, Modifiers::NONE);
    harness.key(Key::PageDown, Modifiers::NONE);
    harness.key(Key::Enter, Modifiers::NONE);

    assert_eq!(
        picked.get_untracked(),
        [Some(Time::new(10, 0)), Some(Time::new(12, 0))]
    );
}

use super::*;
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use be_sdk_beui::{LiveExt, keep};

thread_local! {
    static HEARD: RefCell<Vec<(&'static str, usize)>> = const { RefCell::new(Vec::new()) };
}

struct SwappedRoot;

#[component]
impl BeuiRoot for SwappedRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        let presenting = editor.presenting().signal();
        view! {
            <Root>
                <Layers>
                    <Show value={move || !presenting.get()}>
                        <Hearing editor name="before" />
                    </Show>
                    <Show value={presenting}>
                        <Hearing editor name="after" />
                    </Show>
                </Layers>
            </Root>
        }
    }
}

#[component]
fn Hearing(editor: Editor, name: &'static str) -> NodeId {
    let times = create_signal(0_usize);
    keep(editor.on_reveal(move |_| {
        times.update(|times| *times += 1);
        HEARD.with_borrow_mut(|heard| heard.push((name, times.get_untracked())));
    }));
    view! {
        <Frame />
    }
}

fn reveal(test: &mut BeuiTest<SwappedRoot>, key: &str) {
    test.open_at(be_sdk_api::SearchLocation {
        key: key.to_owned(),
        text: String::new(),
    });
    test.run();
}

#[test]
fn an_event_goes_to_the_component_shown_by_what_came_with_it() {
    let host = Host::default();
    let mut test = BeuiTest::<SwappedRoot>::new(open(&host, Uuid::new_v4()));
    reveal(&mut test, "one");
    assert_eq!(HEARD.take(), [("before", 1)]);

    host.set_presenting(true);
    reveal(&mut test, "two");
    assert_eq!(HEARD.take(), [("after", 1)]);
}

test_editor!(SwappedRoot);

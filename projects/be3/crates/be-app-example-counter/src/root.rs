use be_sdk_beui::Loaded;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::Root;
use be_sdk_beui::{ContentExt, Creation, Editor};
use be_type_example_counter::CounterContent;
use uuid::Uuid;

mod joined;
mod ui;

use ui::Counter;

pub struct CounterRoot;

#[component]
impl be_sdk_beui::BeuiRoot for CounterRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        view! {
            <Root>
                <Loaded>
                    <Counter editor={editor} />
                </Loaded>
            </Root>
        }
    }

    /// Counts with whoever hosts the counter.
    #[component]
    fn Join(editor: Editor) -> Root {
        view! {
            <Root>
                <joined::Joined editor={editor} />
            </Root>
        }
    }

    fn create_block(creation: &Creation) -> Result<Uuid, String> {
        Ok(creation.create(&CounterContent::default()))
    }
}

/// The counter's host component (projects/be3/guides/apps/host_services.md, "Host components"): once its
/// block's content arrives it adds one (projects/be3/guides/apps/runtime.md, "Headless"), and then it
/// counts for those who joined (`joined::host`).
pub struct CounterHost;

#[component]
impl be_sdk_beui::BeuiRoot for CounterHost {
    fn host(editor: Editor) {
        let counter = editor.content::<CounterContent>(editor.block_id()).signal();
        let added = std::cell::Cell::new(false);
        create_effect(move || {
            if counter.ready().is_ok() && !added.replace(true) {
                counter.operate(be_type_example_counter::Counter::add(1));
            }
        });
        joined::host(editor, counter);
    }
}

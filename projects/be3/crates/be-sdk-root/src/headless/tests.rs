use super::*;
use uuid::Uuid;

mod a_frame_with_no_app_to_wait_for_asks_the_host_nothing;
mod a_list_that_changes_after_its_frame_wants_another_until_that_reconciles_it;
mod an_app_that_fails_is_let_go_of_told_and_not_spawned_again_while_listed;
mod an_app_that_never_loads_holds_up_no_other_and_goes_once_it_times_out;
mod apps_go_once_listed_no_more_or_once_the_root_reaches_the_stack_anew;

/// A stub app: which editor it runs, and why it failed once it did.
#[derive(Clone)]
struct App {
    key: u64,
    failure: Rc<RefCell<Option<String>>>,
    /// Whether it is held still by anything but the stubs' record.
    held: Rc<()>,
}

/// Stub apps, recording what was spawned and told.
#[derive(Default)]
struct Stubs {
    spawned: Vec<App>,
    told: Vec<(u64, String)>,
}

impl Apps for Stubs {
    type App = App;

    fn spawn(&mut self, editor: &HeadlessEditor, _: Duration) -> App {
        let app = App {
            key: editor.key,
            failure: Rc::default(),
            held: Rc::new(()),
        };
        self.spawned.push(app.clone());
        app
    }

    fn failure(&self, app: &App) -> Option<String> {
        app.failure.borrow().clone()
    }

    fn failed(&mut self, editor: &HeadlessEditor, why: String) {
        self.told.push((editor.key, why));
    }
}

impl Stubs {
    /// Whether the app last spawned for `key` is still held by the headless editors: the stubs
    /// hold it once, so more means it runs.
    fn runs(&self, key: u64) -> bool {
        self.spawned
            .iter()
            .rev()
            .find(|app| app.key == key)
            .is_some_and(|app| Rc::strong_count(&app.held) > 1)
    }
}

fn editor(key: u64) -> HeadlessEditor {
    HeadlessEditor {
        key,
        app: "be3.counter".to_owned(),
        module: "counter.wasm".to_owned(),
        role: be_wasm_stack_api::HeadlessRole::Host {
            block: Uuid::from_bytes([key as u8; 16]),
            host: uuid::Uuid::from_bytes([9; 16]),
        },
    }
}

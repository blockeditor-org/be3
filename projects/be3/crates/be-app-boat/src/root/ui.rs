use be_sdk_beui::Editor;
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;

use super::list::Sandboxes;
use super::sign_in::SignIn;
use super::state::State;

pub(super) const SPACING: Space = Space::Sm;

/// The block's page: why it can't run on the web, the sign-in page while the viewer has no
/// key boat takes for the block's account, and otherwise the sandboxes.
#[component]
pub fn Boat(editor: Editor) -> NodeId {
    let state = State::new(editor);
    let web = state.web;
    let not_on_the_web = move || {
        view! {
            <Show
                value={move || state.key.with(Option::is_none) || state.reconnecting.get()}
                fallback={move || view! {
                    <Sandboxes state />
                }}
            >
                <SignIn state />
            </Show>
        }
    };
    view! {
        <Frame>
            <Show value={web} fallback={not_on_the_web}>
                <OnTheWeb />
            </Show>
        </Frame>
    }
}

#[component]
fn OnTheWeb() -> NodeId {
    view! {
        <Page title="boat.dev is not available on the web" @test_id="boat.web">
            <Text style=TextStyle::PARAGRAPH>
                "boat.dev answers only its own pages, so a browser keeps this page from reaching \
                 it. Open this block in the be3 app on a computer to see and start your sandboxes."
            </Text>
        </Page>
    }
}

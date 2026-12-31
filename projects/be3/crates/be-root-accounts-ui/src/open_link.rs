use beui::NodeId;
use beui::reactive::*;
use beui::styled::*;

use crate::ErrorText;
use crate::step::StepPage;

/// Opening a link somebody sent, before there is an account: an invite, a shared file's or a
/// contact's, which names its server.
#[component]
pub fn LinkPage(
    /// Whether what was handed over is being asked about.
    reading: Memo<bool>,
    /// Why it opens nothing.
    error: Memo<Option<String>>,
    unread: Memo<Option<String>>,
    back: Callback<()>,
    on_open: Callback<String>,
    on_again: Callback<()>,
) -> NodeId {
    let link = create_signal(String::new());
    // Shown as typed, and a secret all the same: whoever has the link can use it.
    takes_secret(create_memo(|| true));
    provide_secret_text();
    let empty = create_memo(move || link.with(|link| link.trim().is_empty()));
    let go = Callback::new(move |()| {
        if !empty.get_untracked() {
            let typed = link.get_untracked();
            link.set(String::new());
            on_open.call(typed);
        }
    });
    view! {
        <StepPage
            title="Open a link"
            description="An invite, a shared file or a contact. You sign in next, at the server the link is from."
            back={back}
            actions={move || view! {
                <Button
                    label="Continue"
                    role=ButtonRole::Primary
                    wide=true
                    busy={reading}
                    disabled={empty}
                    @test_id="account.continue"
                    on_click={go}
                />
            }}
        >
            <Form on_submit={go}>
                <Field label="Link">
                    <TextInput value={link} label="Link" focused=true @test_id="account.link" />
                </Field>
                <List spacing=Space::None>
                    <ErrorText text={error} />
                    <UnreadLink why={unread} on_again />
                </List>
            </Form>
        </StepPage>
    }
}

/// Why the link that waits could not be asked about, and asking again.
#[component]
pub(crate) fn UnreadLink(why: Memo<Option<String>>, on_again: Callback<()>) -> NodeId {
    view! {
        <List spacing=Space::None>
            <Show value={why}>|why: ReadSignal<String>|
                <List spacing=Space::Md>
                    <Text color=TextColor::Danger>{why}</Text>
                    <Button
                        label="Try the link again"
                        wide=true
                        @test_id="account.link-again"
                        on_click={move || on_again.call(())}
                    />
                </List>
            </Show>
        </List>
    }
}

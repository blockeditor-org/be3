use beui::NodeId;
use beui::reactive::*;
use beui::styled::*;

use crate::ErrorText;
use crate::step::StepPage;

/// Opening a link somebody sent, before there is an account: an invite, a shared file's or a
/// contact's, which names its server.
#[component]
pub fn LinkPage(
    error: Memo<Option<String>>,
    back: Callback<()>,
    on_open: Callback<String>,
) -> NodeId {
    let link = create_signal(String::new());
    // Shown as typed, and a secret all the same: whoever has the link can use it.
    takes_secret(create_memo(|| true));
    provide_secret_text();
    let empty = create_memo(move || link.with(|link| link.trim().is_empty()));
    let go = Callback::new(move |()| {
        if !empty.get_untracked() {
            on_open.call(link.get_untracked());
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
                <ErrorText text={error} />
            </Form>
        </StepPage>
    }
}

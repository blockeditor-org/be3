//! The sign-in page: how to make a boat.dev key, and the fields to paste it and its expiry
//! into, checked with `GET /me` before it is kept.

use be_sdk_beui::beui::datetime::{DateTime, Time};
use be_sdk_beui::beui::icons::ICON_EXTERNAL_LINK;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Align, Direction, NodeId};
use be_type_boat::BoatKey;

use super::state::State;
use super::ui::SPACING;
use crate::api::{self, ACTIONS, API_KEYS, Account, BoatError, KEY_DAYS};
use crate::time::DAY;

#[component]
// A view! prop takes its own closure: a reference to the function does not live long enough.
#[allow(clippy::redundant_closure)]
pub(super) fn SignIn(state: State) -> NodeId {
    let editor = state.editor;
    let read_only = editor.read_only();
    let organization =
        create_memo(move || state.filters.with(|filters| filters.organization.clone()));
    let organization_draft = create_linked_signal(move || organization.get());
    let secret = create_signal(String::new());
    let today =
        DateTime::from_unix(be_sdk_beui::beui::reactive::wall_clock().as_secs() as i64).date;
    let expiry = create_signal(Some(DateTime::new(
        today.add_days(KEY_DAYS),
        Time::MIDNIGHT,
    )));
    let checking = create_signal(false);
    let problem = create_signal(None::<String>);
    let reconnecting = state.reconnecting;
    let heading = create_memo(move || match state.key.with(Option::is_some) {
        true => "Reconnect to boat.dev".to_owned(),
        false => "Connect to boat.dev".to_owned(),
    });
    let whose = create_memo(move || {
        match organization.get() {
        organization if organization.is_empty() => {
            "Make the key in your own boat.dev account. To show an organization's sandboxes instead, make it there and name the organization below.".to_owned()
        }
        organization => format!("Make the key in the {organization} organization: an organization's key sees only that organization."),
    }
    });
    let actions = ACTIONS.join(", ");
    let command = api::create_command();
    let unchecked = create_memo(move || {
        checking.get()
            || secret.with(|secret| secret.trim().is_empty())
            || expiry.with(Option::is_none)
    });
    let connect = move || {
        let key = secret.get_untracked().trim().to_owned();
        let Some(expires) = expiry.get_untracked() else {
            return;
        };
        if key.is_empty() || checking.get_untracked() {
            return;
        }
        checking.set(true);
        problem.set(None);
        let account = Account {
            key: key.clone(),
            organization: organization.get_untracked(),
        };
        let expires = expires.date.days() * DAY;
        editor.then(api::me(&editor.host(), &account), move |answer| {
            checking.set(false);
            match answer {
                Ok(login) => {
                    let kept = state.keep_key(BoatKey {
                        secret: key,
                        expires,
                        login,
                    });
                    match kept {
                        true => secret.set(String::new()),
                        false => problem.set(Some(
                            "Your settings haven't loaded yet, so the key couldn't be kept. Try again in a moment."
                                .to_owned(),
                        )),
                    }
                }
                Err(BoatError::Reconnect { expired: true }) => {
                    problem.set(Some("boat.dev says this key has expired.".to_owned()))
                }
                Err(BoatError::Reconnect { expired: false }) => problem.set(Some(
                    "boat.dev doesn't accept this key. Check that all of it was pasted.".to_owned(),
                )),
                Err(error) => problem.set(Some(error.to_string())),
            }
        });
    };
    let open_keys = move || {
        editor.then(editor.host().open_url(API_KEYS), |_| {});
    };
    let replacing = create_memo(move || reconnecting.get() && state.key.with(Option::is_some));
    view! {
        <Page
            title={heading}
            description="This block lists your boat.dev sandboxes and starts and stops them with an API \
                     key of your own. The key is kept in your settings, where only you can read it."
            @test_id="boat.sign-in"
        >
            <Section title="1. Open boat.dev's API Keys tab">
                <Text style=TextStyle::CAPTION>{whose}</Text>
                <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                    <Button
                        label="Open API Keys"
                        glyph=ICON_EXTERNAL_LINK
                        @test_id="boat.sign-in.open"
                        on_click={move || open_keys()}
                    />
                </List>
            </Section>
            <Section title="2. Make a key with these actions">
                <Text style=TextStyle::CODE @test_id="boat.sign-in.actions">{actions}</Text>
                <Text style=TextStyle::CAPTION>
                    {format!("Set it to expire in {KEY_DAYS} days, the longest boat.dev allows. Or make it with boat's command line:")}
                </Text>
                <TextInput
                    value={create_signal(command)}
                    label="Command"
                    copyable=true
                    @test_id="boat.sign-in.command"
                />
            </Section>
            <Section title="3. Connect with it">
                <Form on_submit={move |()| connect()}>
                    <Field label="Organization" description="By name or id">
                        <TextInput
                            value={organization_draft}
                            label="Organization"
                            placeholder="Your own account"
                            disabled={read_only}
                            @test_id="boat.sign-in.organization"
                            on_submit={move |value: String| state.set_organization(value)}
                            on_focus_change={move |focused: bool| {
                                if !focused && organization_draft.get_untracked() != organization.get_untracked() {
                                    state.set_organization(organization_draft.get_untracked());
                                }
                            }}
                        />
                    </Field>
                    <Field label="API key">
                        <TextInput
                            value={secret}
                            label="API key"
                            placeholder="boat_..."
                            kind=InputKind::Password
                            @test_id="boat.sign-in.key"
                        />
                    </Field>
                    <Field
                        label="Expires on"
                        description="boat.dev doesn't say when a key expires, so this is when the block reminds you to make a new one."
                    >
                        <DateTimePicker
                            value={expiry}
                            parts=DateTimeParts::Date
                            label="Expires on"
                            min={Some(today)}
                            today={Some(today)}
                        />
                    </Field>
                    <Show value={problem}>|problem: ReadSignal<String>|
                        <Text color=TextColor::Danger @test_id="boat.sign-in.problem">
                            {problem}
                        </Text>
                    </Show>
                    <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                        <Button
                            label="Connect"
                            variant=ButtonVariant::Primary
                            disabled={unchecked}
                            busy={checking}
                            @test_id="boat.sign-in.connect"
                            on_click={move || connect()}
                        />
                        <Show value={replacing}>
                            <Button
                                label="Cancel"
                                @test_id="boat.sign-in.cancel"
                                on_click={move || reconnecting.set(false)}
                            />
                        </Show>
                    </List>
                </Form>
            </Section>
        </Page>
    }
}

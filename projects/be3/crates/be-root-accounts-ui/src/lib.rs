use beui::icons::{ICON_CHEVRON_DOWN, ICON_CLOUD, ICON_ELLIPSIS, ICON_MONITOR, ICON_PLUS};
use beui::reactive::*;
use beui::styled::*;
use beui::{Align, Direction, Justify, NodeId, TextAlign};

mod attach;
mod detach;
mod keys;
mod open_link;
mod sign_in;
mod step;
mod welcome;

pub use attach::{AttachPage, AttachToPage};
use be_wasm_stack_api::AttachedTo;
pub use detach::DetachPage;
pub use keys::{RecoveryCheck, RecoveryWords, UnlockPage};
pub use open_link::LinkPage;
pub use sign_in::{GatewayPage, ServerPage, SignInAt, SignInCode, SignInFailedPage, SignInPage};
pub use step::StepPage;
pub use welcome::{AddAccount, Ways, Welcome};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AccountRow {
    pub key: String,
    pub name: String,
    pub email: String,
    pub server: String,
    pub local: bool,
    pub has_last_organization: bool,
    pub current: bool,
    pub companies: Vec<String>,
    /// The account its files were added to.
    pub attached_to: Option<AttachedTo>,
}

#[component]
pub fn ErrorText(text: Memo<Option<String>>) -> NodeId {
    view! {
        <List spacing=Space::None>
            <Show value={text}>|text: ReadSignal<String>|
                <Text color=TextColor::Danger>{text}</Text>
            </Show>
        </List>
    }
}

#[component]
pub fn AccountsScreen(
    accounts: Memo<Vec<AccountRow>>,
    /// What waits for an account, in words: a link that was opened.
    waits: Memo<Option<String>>,
    error: Memo<Option<String>>,
    on_add: Callback<()>,
    on_open: Callback<String>,
    on_choose_organization: Callback<String>,
    on_log_out: Callback<String>,
) -> NodeId {
    let keys = create_memo(move || {
        accounts
            .get()
            .into_iter()
            .map(|account| account.key)
            .collect::<Vec<_>>()
    });
    let asks = create_memo(move || {
        let waits = waits.get();
        waits.unwrap_or_else(|| "Choose an account to continue.".to_owned())
    });
    view! {
        <Page narrow=true title="BE3" description={asks}>
            <List spacing=Space::Lg>
                <ForEach value={keys}>|key: String| {
                    let account = create_memo(move || {
                        accounts
                            .get()
                            .into_iter()
                            .find(|account| account.key == key)
                            .unwrap_or_default()
                    });
                    view! {
                        <AccountCard account on_open on_choose_organization on_log_out />
                    }
                }</ForEach>
                <Button
                    label="Add account"
                    glyph=ICON_PLUS
                    @test_id="account.add"
                    on_click={move || on_add.call(())}
                />
                <ErrorText text={error} />
            </List>
        </Page>
    }
}

#[component]
fn AccountCard(
    account: Memo<AccountRow>,
    on_open: Callback<String>,
    on_choose_organization: Callback<String>,
    on_log_out: Callback<String>,
) -> NodeId {
    let name = create_memo(move || account.get().name);
    let key = create_memo(move || account.get().key);
    view! {
        <Card>
            <List spacing=Space::Sm>
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                    <ListItem grow=1.0>
                        <Text size=TextSize::Name>{name}</Text>
                    </ListItem>
                    <Button
                        label="Account options"
                        glyph=ICON_ELLIPSIS
                        icon_only=true
                        @test_id={format!("account.options.{}", name.get_untracked())}
                        menu={view! {
                            <MenuItem
                                label={move || leave_label(account.get().local).to_owned()}
                                on_click={move || on_log_out.call(key.get_untracked())}
                            />
                        }}
                    />
                </List>
                <AccountDetails account />
                <List
                    direction=Direction::Horizontal
                    align=Align::Center
                    justify=Justify::End
                    spacing=Space::Xs
                >
                    <Tooltip
                        label={move || match account.get().has_last_organization {
                            true => "Open the last organization used".to_owned(),
                            false => "Choose an organization".to_owned(),
                        }}
                    >
                        <Button
                            label="Open"
                            role=ButtonRole::Primary
                            @test_id={format!("account.open.{}", name.get_untracked())}
                            on_click={move || on_open.call(key.get_untracked())}
                        />
                    </Tooltip>
                    <Button
                        icon_only=true
                        glyph=ICON_CHEVRON_DOWN
                        label="Open a different organization"
                        @test_id={format!("account.choose.{}", name.get_untracked())}
                        on_click={move || on_choose_organization.call(key.get_untracked())}
                    />
                </List>
            </List>
        </Card>
    }
}

#[component]
pub fn AccountDetails(account: Memo<AccountRow>) -> NodeId {
    let email = create_memo(move || account.get().email);
    let server = create_memo(move || account.get().server);
    let glyph = create_memo(move || match account.get().local {
        true => ICON_MONITOR,
        false => ICON_CLOUD,
    });
    let seen_by = create_memo(move || administrators_note(&account.get().companies));
    let attached = create_memo(move || {
        let to = account.get().attached_to?;
        let name = to.name;
        Some(match to.stays {
            true => format!("Its files were added to {name}. Some stayed here, or were not taken."),
            false => format!(
                "Its files are being added to {name}. It goes from this device once all are there."
            ),
        })
    });
    view! {
        <List spacing=Space::Xs2>
            <Show value={move || !email.get().is_empty()}>
                <Text style=TextStyle::CAPTION>{email}</Text>
            </Show>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xs>
                <Text size=TextSize::Detail align=TextAlign::Center>
                    <Icon glyph={glyph} />
                </Text>
                <Text style=TextStyle::CAPTION>{server}</Text>
            </List>
            <Show value={move || !seen_by.get().is_empty()}>
                <Text style=TextStyle::CAPTION>{seen_by}</Text>
            </Show>
            <Show value={attached}>|attached: ReadSignal<String>|
                <Text style=TextStyle::CAPTION>{attached}</Text>
            </Show>
        </List>
    }
}

pub fn leave_label(local: bool) -> &'static str {
    match local {
        true => "Remove account…",
        false => "Log out",
    }
}

fn administrators_note(companies: &[String]) -> String {
    let named = match companies {
        [] => return String::new(),
        [only] => only.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    };
    let place = match companies.len() {
        1 => "there",
        _ => "in each",
    };
    format!("The administrators of {named} can read your settings and blocks {place}.")
}

#[cfg(test)]
mod tests;

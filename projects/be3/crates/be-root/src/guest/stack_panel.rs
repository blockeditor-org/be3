//! The Block Stack State panel: what the stack's instance the root reaches says of itself
//! (`stack.state`) beside its saving (`stack.saving`), as be-host's own panel showed its stack.

use be_wasm_stack_api::{StackStateShown, SyncState};

use super::*;

/// What a Block Stack State panel shows: the stack's state once it said it, and its saving.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct StackShown {
    pub(super) state: Option<StackStateShown>,
    pub(super) saving: SavingState,
}

/// An id as its hyphenated hex.
fn id(bytes: [u8; 16]) -> String {
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

/// Whose blocks the stack holds, once it said.
fn stack_owners(shown: &StackShown) -> Vec<(u8, String)> {
    let Some((account, organization)) = shown
        .state
        .as_ref()
        .and_then(|state| state.account.zip(state.organization))
    else {
        return Vec::new();
    };
    vec![
        (0, format!("Account: {}", id(account))),
        (0, format!("Organization: {}", id(organization))),
    ]
}

/// The lines a Block Stack State panel shows of `shown` under its owners, each with how far it
/// is indented.
pub(super) fn stack_lines(shown: &StackShown) -> Vec<(u8, String)> {
    let Some(state) = &shown.state else {
        return vec![(0, "The block stack has not said how it is yet.".to_owned())];
    };
    let field = |indent: u8, label: &str, value: String| (indent, format!("{label}: {value}"));
    let mut lines = Vec::new();
    let peer = if state.running { "Running" } else { "Off" };
    lines.push(field(0, "Peer", peer.to_owned()));
    let connection = match &shown.saving.sync {
        SyncState::Saved => "Connected".to_owned(),
        SyncState::Connecting => "Connecting".to_owned(),
        SyncState::Syncing => "Connected, syncing".to_owned(),
        SyncState::Offline(waiting) => format!("Offline, {waiting} change(s) to send"),
        SyncState::Failed(why) => format!("Not syncing: {why}"),
    };
    lines.push(field(0, "Connection", connection));
    let graph = state
        .roots
        .map_or_else(|| "Loading".to_owned(), |roots| format!("{roots} root(s)"));
    lines.push(field(0, "Graph", graph));
    lines.push(field(0, "Live blocks", state.live_blocks.to_string()));
    let changes = match shown.saving.unsaved {
        false => "Saved on this device".to_owned(),
        true => "Not all saved on this device yet".to_owned(),
    };
    lines.push(field(0, "Changes", changes));
    lines.push(field(0, "Waiting to sync", state.waiting.to_string()));
    lines.push(field(0, "Set aside", shown.saving.unsent.to_string()));
    lines.push(field(
        0,
        "Merge conflicts",
        state.conflicted.len().to_string(),
    ));
    for block in &state.conflicted {
        lines.push(field(1, "Conflicted", id(*block)));
    }
    let error = state.error.clone().unwrap_or_else(|| "None".to_owned());
    lines.push(field(0, "Error", error));
    lines
}

/// The block stack's state, a line a field under its heading, scrolling.
#[component]
pub(super) fn BlockStackPanel(shown: Signal<StackShown>) -> NodeId {
    view! {
        <Page title="Block Stack">
            <List spacing=Space::Xs>
                <Lines lines={move || shown.with(stack_owners)} />
                <Lines lines={move || shown.with(stack_lines)} @test_id="stack.state" />
            </List>
        </Page>
    }
}

/// Lines apart from each other (by a field's label, or a conflicted block's id), so each keys its
/// row, with how far each is indented.
#[component]
fn Lines(lines: Prop<Vec<(u8, String)>>) -> NodeId {
    view! {
        <List spacing=Space::Xs>
            <ForEach value={lines}>|(indent, text): (u8, String)| {
                let padding = match indent {
                    0 => Padding::ZERO,
                    _ => Padding::ZERO.left(Space::Lg),
                };
                view! {
                    <Frame padding={padding}>
                        <Text style=TextStyle::CODE>{text}</Text>
                    </Frame>
                }
            }</ForEach>
        </List>
    }
}

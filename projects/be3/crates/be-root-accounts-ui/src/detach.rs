use be_sdk_ui::bytes_label;
use be_wasm_stack_api::{Detaching, Fetched, LackingRow, Leaves, NotCarried, SharedBy};
use beui::NodeId;
use beui::reactive::*;
use beui::styled::*;

use crate::ErrorText;
use crate::attach::{File, Group, GroupOfFiles, amount, count, named, not_carried, shared_by};
use crate::step::StepPage;

/// What becomes of the files of the account `of`, which is open, as it goes on without its server
/// on this device alone: what that means, before any of it is done, and how far it is.
#[component]
pub fn DetachPage(
    of: Memo<String>,
    detaching: Memo<Detaching>,
    /// How many bytes more this device may keep, if it says.
    free: Memo<Option<u64>>,
    /// Whether they are kept in a browser.
    kept_in_browser: Memo<bool>,
    on_detach: Callback<()>,
    on_again: Callback<()>,
    on_cancel: Callback<()>,
) -> NodeId {
    let leaves = create_memo(move || {
        detaching.with(|detaching| match detaching {
            Detaching::Asks(leaves) => Some(leaves.clone()),
            _ => None,
        })
    });
    let fetched = create_memo(move || {
        detaching.with(|detaching| match detaching {
            Detaching::Fetching(fetched) => Some(*fetched),
            _ => None,
        })
    });
    let failed = create_memo(move || {
        detaching.with(|detaching| match detaching {
            Detaching::Failed(why) => Some(why.clone()),
            _ => None,
        })
    });
    let lacking = create_memo(move || {
        detaching.with(|detaching| match detaching {
            Detaching::Lacking(rows) => Some(lacking_group(rows)),
            _ => None,
        })
    });
    // Nothing brings that back.
    let lost = create_memo(move || {
        detaching.with(|detaching| match detaching {
            Detaching::Lacking(rows) => rows.iter().all(|row| row.why == NotCarried::Lost),
            _ => false,
        })
    });
    let is = move |stands: Detaching| {
        create_memo(move || detaching.with(|detaching| *detaching == stands))
    };
    let finishing = is(Detaching::Finishing);
    let asks = create_memo(move || leaves.with(Option::is_some));
    let stopped =
        create_memo(move || failed.with(Option::is_some) || lacking.with(Option::is_some));
    view! {
        <StepPage
            title="Keep files on this device only"
            description={move || format!(
                "The files of {} stay here and no longer sync. Nothing is taken from the account.",
                of.get()
            )}
            actions={move || view! {
                <Show value={asks}>
                    <Button
                        label="Detach"
                        role=ButtonRole::Primary
                        wide=true
                        @test_id="detach.start"
                        on_click={on_detach}
                    />
                </Show>
                <Show value={stopped}>
                    <Button
                        label={move || match lost.get() {
                            true => "Go on without it",
                            false => "Try again",
                        }}
                        role=ButtonRole::Primary
                        wide=true
                        @test_id="detach.again"
                        on_click={on_again}
                    />
                </Show>
                <Button
                    label="Cancel"
                    wide=true
                    disabled={finishing}
                    @test_id="detach.cancel"
                    on_click={on_cancel}
                />
            }}
        >
            <Show value={is(Detaching::Looking)}>
                <LoadingState label="Looking at your files" />
            </Show>
            <Show value={is(Detaching::Offline)}>
                <Text @test_id="detach.offline">
                    "This needs a connection. It goes on by itself once you’re back online."
                </Text>
            </Show>
            <Show value={finishing}>
                <LoadingState label="Keeping your files here" />
            </Show>
            <Show value={leaves}>|leaves: ReadSignal<Leaves>|
                <Warning of leaves free kept_in_browser />
            </Show>
            <Show value={fetched}>|fetched: ReadSignal<Fetched>|
                <Fetches fetched />
            </Show>
            <Show value={failed}>|why: ReadSignal<String>|
                <Text color=TextColor::Danger>{why}</Text>
            </Show>
            <Show value={lacking}>|lacking: ReadSignal<Group>|
                <List spacing=Space::Lg @test_id="detach.lacking">
                    <Text color=TextColor::Danger>
                        {move || match lost.get() {
                            true => {
                                "The server has lost some of what is in these files, and nobody \
                                 can have it any more. What is left of them can still be kept here."
                            }
                            false => "Some files can’t be had whole, so nothing was detached.",
                        }}
                    </Text>
                    <GroupOfFiles group={lacking} />
                </List>
            </Show>
        </StepPage>
    }
}

#[component]
fn Warning(
    of: Memo<String>,
    leaves: ReadSignal<Leaves>,
    free: Memo<Option<u64>>,
    kept_in_browser: Memo<bool>,
) -> NodeId {
    let copies = create_memo(move || {
        format!(
            "You will have two copies: one here, and one in {}, on its other devices too. A change \
             in one doesn’t reach the other until you attach to the same account again.",
            of.get()
        )
    });
    let loses = create_memo(move || match kept_in_browser.get() {
        true => {
            "Clearing this site’s data, or losing this device, loses the copy here. No recovery \
             words bring it back."
                .to_owned()
        }
        false => {
            "Losing this device loses the copy here. No recovery words bring it back.".to_owned()
        }
    });
    let download = create_memo(move || {
        let (files, bytes) = leaves.with(|leaves| (leaves.files, leaves.bytes));
        format!(
            "There are {}. What isn’t here yet is downloaded first.",
            amount(files, bytes)
        )
    });
    let lacks = create_memo(move || {
        let (free, bytes) = (free.get()?, leaves.with(|leaves| leaves.bytes));
        (free < bytes).then(|| {
            format!(
                "This device has {} free, which may be too little.",
                bytes_label(free)
            )
        })
    });
    let left = create_memo(move || Some(leaves.with(left_group)));
    view! {
        <List spacing=Space::Lg>
            <Text>{copies}</Text>
            <Text>{loses}</Text>
            <Text>"Chats come along to read only."</Text>
            <Text color=TextColor::Muted @test_id="detach.all">{download}</Text>
            <ErrorText text={lacks} />
            <Show value={left}>|left: ReadSignal<Group>|
                <GroupOfFiles group={left} />
            </Show>
        </List>
    }
}

#[component]
fn Fetches(fetched: ReadSignal<Fetched>) -> NodeId {
    let share = create_memo(move || {
        fetched.with(|fetched| (fetched.of > 0).then(|| fetched.files as f32 / fetched.of as f32))
    });
    let far = create_memo(move || {
        let Fetched { files, of, bytes } = fetched.get();
        match (of, bytes) {
            (0, _) => "Sending what is still to be sent".to_owned(),
            (of, 0) => format!("{files} of {} are here", count(of)),
            (of, bytes) => format!(
                "{files} of {} are here, {} downloaded",
                count(of),
                bytes_label(bytes)
            ),
        }
    });
    view! {
        <List spacing=Space::Sm>
            <Progress value={share} label="Downloading your files" />
            <Text color=TextColor::Muted @test_id="detach.fetched">{far}</Text>
        </List>
    }
}

/// What stays with the account on the server, by name.
fn left_group(leaves: &Leaves) -> Group {
    let line = |name: String, detail: &str| File {
        name,
        goes: None,
        detail: detail.to_owned(),
    };
    let others = leaves.others.iter().map(|other| {
        let by = match &other.by {
            SharedBy::You => String::new(),
            by => format!("Shared by {}", shared_by(by)),
        };
        line(named(other.name.as_ref()), &by)
    });
    let companies = (leaves.companies.iter()).map(|name| line(name.clone(), "Company"));
    let kept = (leaves.kept_private > 0)
        .then(|| line(count(leaves.kept_private), "Kept private by others"));
    let rest = ["Contacts, links and sharing", "Settings"].map(|name| line(name.to_owned(), ""));
    Group {
        title: "Stays in the account",
        amount: String::new(),
        says: "",
        told: true,
        files: others.chain(companies).chain(kept).chain(rest).collect(),
    }
}

fn lacking_group(rows: &[LackingRow]) -> Group {
    let file = |row: &LackingRow| File {
        name: named(row.name.as_ref()),
        goes: None,
        detail: not_carried(row.why).to_owned(),
    };
    Group {
        title: "Can’t be had",
        amount: count(rows.len() as u64),
        says: "",
        told: true,
        files: rows.iter().map(file).collect(),
    }
}

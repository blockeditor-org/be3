use be_sdk_ui::bytes_label;
use be_wasm_stack_api::{
    ApartRow, Arrives, AttachedRow, Attaching, Compared, Comparing, Lies, NotCarried, SharedBy,
    SharedIn, There,
};
use beui::icons::ICON_CLOUD;
use beui::reactive::*;
use beui::styled::*;
use beui::{Align, Direction, NodeId};

use crate::step::StepPage;
use crate::{AccountRow, ErrorText};

/// How many files of a group are named.
const NAMED: usize = 200;

/// Which account the files of one kept on this device are added to.
#[component]
pub fn AttachToPage(
    from: Memo<String>,
    accounts: Memo<Vec<AccountRow>>,
    error: Memo<Option<String>>,
    back: Callback<()>,
    on_choose: Callback<String>,
    on_sign_in: Callback<()>,
) -> NodeId {
    view! {
        <StepPage
            title="Attach to an account"
            description={move || format!(
                "The files of “{}” are added to an account that syncs and shares. You see what is added first.",
                from.get()
            )}
            back={back}
        >
            <Section grouped=true>
                <ForEach
                    value={accounts}
                    key={|account: &AccountRow| account.key.clone()}
                >|account: ReadSignal<AccountRow>|
                    <GroupedRow>
                        <ActionRow
                            label={move || account.with(|account| account.name.clone())}
                            detail={move || account.with(|account| match account.email.is_empty() {
                                true => account.server.clone(),
                                false => account.email.clone(),
                            })}
                            glyph=ICON_CLOUD
                            trailing=RowTrailing::Chevron
                            @test_id={account.with_untracked(|account| format!("attach.to.{}", account.name))}
                            on_click={move || on_choose.call(account.with_untracked(|account| account.key.clone()))}
                        />
                    </GroupedRow>
                </ForEach>
                <GroupedRow>
                    <ActionRow
                        label="Sign in or create an account"
                        glyph=ICON_CLOUD
                        trailing=RowTrailing::Chevron
                        @test_id="welcome.sign-in"
                        on_click={on_sign_in}
                    />
                </GroupedRow>
            </Section>
            <ErrorText text={error} />
        </StepPage>
    }
}

/// What becomes of the files of an account kept on this device as it is attached to the one `to`
/// names, before any of them is sent.
#[component]
pub fn AttachPage(
    to: Memo<String>,
    attaching: Memo<Attaching>,
    /// How many edits of the account opened are kept back: a file made again that was refused once
    /// is not added while it waits there.
    refused: Memo<usize>,
    on_refused: Callback<()>,
    on_add: Callback<()>,
    on_again: Callback<()>,
    /// The other accounts of this device on the server of this one.
    beside: Memo<Vec<AccountRow>>,
    on_move: Callback<String>,
    on_switch: Callback<()>,
    on_cancel: Callback<()>,
) -> NodeId {
    let from = create_memo(move || attaching.with(|attaching| attaching.from.clone()));
    let busy = create_memo(move || attaching.with(|attaching| attaching.busy));
    let moving = create_memo(move || {
        attaching.with(|attaching| match &attaching.comparing {
            Comparing::Moving(from) => Some(format!("Moving files from “{from}”")),
            _ => None,
        })
    });
    let held = create_memo(move || busy.get() || moving.with(Option::is_some));
    let error = create_memo(move || attaching.with(|attaching| attaching.error.clone()));
    let compared = create_memo(move || {
        attaching.with(|attaching| match &attaching.comparing {
            Comparing::Done(compared) => Some(compared.clone()),
            _ => None,
        })
    });
    let failed = create_memo(move || {
        attaching.with(|attaching| match &attaching.comparing {
            Comparing::Failed(why) => Some(why.clone()),
            _ => None,
        })
    });
    let is = move |comparing: Comparing| {
        create_memo(move || attaching.with(|attaching| attaching.comparing == comparing))
    };
    let stopped = create_memo(move || {
        compared
            .with(|compared| (compared.as_ref()).is_none_or(|it| it.lacks > 0 || in_another(it)))
    });
    let empty = create_memo(move || {
        compared.with(|compared| compared.as_ref().is_some_and(|it| added(it).0 == 0))
    });
    view! {
        <StepPage
            title="What will be added"
            description={move || format!(
                "The files of “{}” go to {} and all its devices. Nothing is sent before you add them.",
                from.get(),
                to.get()
            )}
            actions={move || view! {
                <Button
                    label={move || match empty.get() {
                        true => "Finish".to_owned(),
                        false => "Add files".to_owned(),
                    }}
                    role=ButtonRole::Primary
                    wide=true
                    busy
                    disabled={move || stopped.get() || held.get()}
                    @test_id="attach.add"
                    on_click={on_add}
                />
                <Button
                    label="Use a different account"
                    wide=true
                    disabled={held}
                    @test_id="account.switch"
                    on_click={on_switch}
                />
                <Button
                    label="Cancel"
                    wide=true
                    disabled={held}
                    @test_id="attach.cancel"
                    on_click={on_cancel}
                />
            }}
        >
            <Show value={is(Comparing::UnderWay)}>
                <LoadingState label="Comparing your files" />
            </Show>
            <Show value={moving}>|label: ReadSignal<String>|
                <LoadingState label />
            </Show>
            <Show value={is(Comparing::Offline)}>
                <Text @test_id="attach.offline">
                    "You’re offline. This shows once the server says what it has."
                </Text>
            </Show>
            <Show value={failed}>|why: ReadSignal<String>|
                <List spacing=Space::Md>
                    <Text color=TextColor::Danger>{why}</Text>
                    <Button
                        label="Try again"
                        wide=true
                        @test_id="attach.again"
                        on_click={on_again}
                    />
                </List>
            </Show>
            <Show value={move || refused.get() > 0}>
                <List spacing=Space::Md>
                    <Text>
                        "Some edits were not taken before. Their files are only added once you \
                         send or discard them."
                    </Text>
                    <Button
                        label="See unsent edits"
                        wide=true
                        @test_id="attach.unsent"
                        on_click={on_refused}
                    />
                </List>
            </Show>
            <Show value={compared}>|compared: ReadSignal<Compared>|
                <List spacing=Space::Lg>
                    <Brings from refused compared />
                    <Show value={create_memo(move || compared.with(in_another))}>
                        <MoveHere beside on_move />
                    </Show>
                </List>
            </Show>
            <ErrorText text={error} />
        </StepPage>
    }
}

fn in_another(compared: &Compared) -> bool {
    let mut rows = compared.rows.iter();
    rows.any(|row| row.arrives == Arrives::Another)
}

/// A way for the files that another account has to come to this one.
#[component]
fn MoveHere(beside: Memo<Vec<AccountRow>>, on_move: Callback<String>) -> NodeId {
    let says = create_memo(move || {
        match beside.with(Vec::is_empty) {
            true => {
                "If that account is yours too, sign in to it on this device. Its files \
                         can be moved here then."
            }
            false => {
                "If that account is yours too, move them here with all that is in them. \
                         They leave it on all its devices, and the two become contacts."
            }
        }
        .to_owned()
    });
    view! {
        <List spacing=Space::Md>
            <Text>{says}</Text>
            <ForEach
                value={beside}
                key={|account: &AccountRow| account.key.clone()}
            >|account: ReadSignal<AccountRow>|
                <Button
                    label={move || account.with(|account| format!("Move them from “{}”", account.name))}
                    wide=true
                    @test_id={account.with_untracked(|account| format!("attach.move.{}", account.name))}
                    on_click={move || on_move.call(account.with_untracked(|account| account.key.clone()))}
                />
            </ForEach>
        </List>
    }
}

#[component]
fn Brings(from: Memo<String>, refused: Memo<usize>, compared: ReadSignal<Compared>) -> NodeId {
    let groups = create_memo(move || compared.with(groups));
    let lacks = create_memo(move || {
        let lacks = compared.with(|compared| compared.lacks);
        (lacks > 0).then(|| {
            let lacks = bytes_label(lacks);
            format!(
                "There is {lacks} too little room. Make some there, or use a different account."
            )
        })
    });
    let all = create_memo(move || {
        let (blocks, bytes) = compared.with(added);
        match (blocks, compared.with(|compared| compared.rows.is_empty())) {
            (0, true) if refused.get() > 0 => "Nothing else is left to add.".to_owned(),
            (0, true) => {
                let from = from.get();
                format!("Nothing is left to add. “{from}” goes from this device.")
            }
            (0, false) => "None of these files can be added.".to_owned(),
            _ => format!("{} in all", amount(blocks, bytes)),
        }
    });
    view! {
        <List spacing=Space::Lg>
            <ErrorText text={lacks} />
            <Text color=TextColor::Muted @test_id="attach.all">{all}</Text>
            <ForEach value={groups} key={|group: &Group| group.title}>|group: ReadSignal<Group>|
                <GroupOfFiles group />
            </ForEach>
        </List>
    }
}

#[component]
pub(crate) fn GroupOfFiles(group: ReadSignal<Group>) -> NodeId {
    let of = move |text: fn(&Group) -> String| create_memo(move || group.with(text));
    let files = create_memo(move || {
        group.with(|group| {
            let named = group.files.iter().take(NAMED).cloned();
            named.enumerate().collect::<Vec<_>>()
        })
    });
    let more = create_memo(move || {
        let more = group.with(|group| group.files.len().saturating_sub(NAMED));
        (more > 0).then(|| format!("And {more} more"))
    });
    let open = create_signal(group.with_untracked(|group| group.told));
    view! {
        <Disclosure
            title={of(|group| group.title.to_owned())}
            detail={of(|group| group.amount.clone())}
            size=TextSize::Body
            open
        >
            <List spacing=Space::Sm>
                <Show value={move || group.with(|group| !group.says.is_empty())}>
                    <Text color=TextColor::Muted>{of(|group| group.says.to_owned())}</Text>
                </Show>
                <ForEach
                    value={files}
                    key={|file: &(usize, File)| file.0}
                >|file: ReadSignal<(usize, File)>|
                    <FileLine file />
                </ForEach>
                <Show value={more}>|more: ReadSignal<String>|
                    <Text style=TextStyle::CAPTION>{more}</Text>
                </Show>
            </List>
        </Disclosure>
    }
}

#[component]
fn FileLine(file: ReadSignal<(usize, File)>) -> NodeId {
    let name = create_memo(move || file.with(|(_, file)| file.name.clone()));
    let detail = create_memo(move || file.with(|(_, file)| file.detail.clone()));
    let goes = create_memo(move || file.with(|(_, file)| file.goes.clone()));
    let weight = create_memo(move || match goes.with(Option::is_some) {
        true => Weight::Medium,
        false => Weight::Regular,
    });
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
            <ListItem grow=1.0>
                <List spacing=Space::None>
                    <Text weight={weight}>{name}</Text>
                    <Show value={goes}>|goes: ReadSignal<String>|
                        <Text style=TextStyle::CAPTION>{goes}</Text>
                    </Show>
                </List>
            </ListItem>
            <Text style=TextStyle::CAPTION>{detail}</Text>
        </List>
    }
}

/// Files that the same becomes of.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Group {
    pub(crate) title: &'static str,
    pub(crate) amount: String,
    pub(crate) says: &'static str,
    /// Open from the start: what the person has to know of.
    pub(crate) told: bool,
    pub(crate) files: Vec<File>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct File {
    pub(crate) name: String,
    /// What it goes onto or into.
    pub(crate) goes: Option<String>,
    pub(crate) detail: String,
}

/// How many blocks are added, and their bytes.
fn added(compared: &Compared) -> (u64, u64) {
    let goes = |row: &&AttachedRow| !row.stays() && row.arrives != Arrives::Another;
    let rows = compared.rows.iter().filter(goes);
    rows.fold((0, 0), |(blocks, bytes), row| {
        (blocks + row.blocks, bytes + row.bytes)
    })
}

/// How each kind of file is told of, in the order they are: whether others see it, and whether it
/// is told openly.
const KINDS: [(fn(Arrives) -> bool, bool, &str, &str, bool); 14] = [
    (
        |arrives| matches!(arrives, Arrives::Another),
        false,
        "In another account",
        "Another account on this server has these, so nothing can be added to this one while it does.",
        true,
    ),
    (
        |arrives| matches!(arrives, Arrives::Stays(_)),
        false,
        "Stay on this device",
        "These can’t be added. The account on this device keeps them.",
        true,
    ),
    (
        |arrives| {
            matches!(
                arrives,
                Arrives::Added | Arrives::MyFiles | Arrives::MyFilesBeside
            )
        },
        true,
        "New files that others see",
        "Everyone who sees what they go into sees them too.",
        true,
    ),
    (
        |arrives| matches!(arrives, Arrives::Changed),
        true,
        "Changed files that others see",
        "Everyone they are shared with sees your changes, merged with what is there.",
        true,
    ),
    (
        |arrives| matches!(arrives, Arrives::Moved | Arrives::Back),
        true,
        "Moved files that others see",
        "They go where they are here, for everyone who sees them or what they go into.",
        true,
    ),
    (
        |arrives| matches!(arrives, Arrives::Deleted),
        true,
        "Deleted files that others see",
        "They go to the trash there, for everyone they are shared with.",
        true,
    ),
    (
        |arrives| matches!(arrives, Arrives::Workspace),
        false,
        "New workspaces",
        "",
        false,
    ),
    (
        |arrives| matches!(arrives, Arrives::MyFiles),
        false,
        "My files",
        "",
        false,
    ),
    (
        |arrives| matches!(arrives, Arrives::MyFilesBeside),
        false,
        "My files, in a workspace of their own",
        "",
        false,
    ),
    (
        |arrives| matches!(arrives, Arrives::Added),
        false,
        "New files",
        "",
        false,
    ),
    (
        |arrives| matches!(arrives, Arrives::Changed),
        false,
        "Changed files",
        "Your changes are merged with what is there.",
        false,
    ),
    (
        |arrives| matches!(arrives, Arrives::Moved),
        false,
        "Moved files",
        "They go where you moved them.",
        false,
    ),
    (
        |arrives| matches!(arrives, Arrives::Back),
        false,
        "Back from the trash",
        "They were deleted there, and changed here since.",
        true,
    ),
    (
        |arrives| matches!(arrives, Arrives::Deleted),
        false,
        "Trash",
        "What you deleted here goes to the trash there.",
        false,
    ),
];

fn groups(compared: &Compared) -> Vec<Group> {
    let mut groups = Vec::new();
    for (kind, others, title, says, told) in KINDS {
        let rows: Vec<&AttachedRow> = (compared.rows.iter())
            .filter(|row| kind(row.arrives) && row.shared.is_some() == others)
            .collect();
        if rows.is_empty() {
            continue;
        }
        let (blocks, bytes) = rows.iter().fold((0, 0), |(blocks, bytes), row| {
            (blocks + row.blocks, bytes + row.bytes)
        });
        groups.push(Group {
            title,
            amount: amount(blocks, bytes),
            says,
            told: told || rows.iter().any(|row| row.there.is_some()),
            files: rows.into_iter().map(file).collect(),
        });
    }
    if !compared.apart.is_empty() {
        groups.push(Group {
            title: "Moved or deleted there",
            amount: count(compared.apart.len() as u64),
            says: "These stay where they are there.",
            told: false,
            files: compared.apart.iter().map(apart).collect(),
        });
    }
    groups
}

fn file(row: &AttachedRow) -> File {
    File {
        name: match row.arrives {
            Arrives::MyFiles | Arrives::MyFilesBeside => "Files and folders".to_owned(),
            _ => named(row.name.as_ref()),
        },
        goes: (row.shared.as_ref().map(shared)).or_else(|| row.there.as_ref().and_then(there)),
        detail: match row.arrives {
            Arrives::Another => String::new(),
            Arrives::Stays(why) => not_carried(why).to_owned(),
            _ => amount(row.blocks, row.bytes),
        },
    }
}

/// Why a file does not go from one account to another.
pub(crate) fn not_carried(why: NotCarried) -> &'static str {
    match why {
        NotCarried::Damaged => "Damaged",
        NotCarried::Lost => "The server has lost some of it",
        NotCarried::Newer => "Needs an update of the app",
        NotCarried::Forged => "The server’s copy can’t be trusted",
        NotCarried::Unsaved => "Has unsaved changes",
        NotCarried::SetAside => "Has changes that were set aside",
        NotCarried::BothWrote => "Written in on both sides",
        NotCarried::Locked => "Can’t be opened in the other account yet",
    }
}

fn apart(row: &ApartRow) -> File {
    let detail = match row.lies {
        Lies::Elsewhere => "",
        Lies::TrashedHere => "In the trash here",
        Lies::TrashedThere => "In the trash there",
    };
    File {
        name: named(row.name.as_ref()),
        goes: None,
        detail: detail.to_owned(),
    }
}

fn shared(shared: &SharedIn) -> String {
    let by = shared_by(&shared.by);
    match &shared.name {
        Some(name) => format!("In “{name}”, shared by {by}"),
        None => format!("Shared by {by}"),
    }
}

pub(crate) fn shared_by(by: &SharedBy) -> &str {
    match by {
        SharedBy::You => "you",
        SharedBy::Contact(name) => name,
        SharedBy::Someone => "someone else",
    }
}

fn there(there: &There) -> Option<String> {
    match there {
        There::In(name) => name.as_ref().map(|name| format!("In “{name}”")),
        There::SameName => Some("Beside one of the same name".to_owned()),
        There::Of(name) => Some(format!("{name} has it")),
    }
}

pub(crate) fn named(name: Option<&String>) -> String {
    name.cloned().unwrap_or_else(|| "Untitled".to_owned())
}

pub(crate) fn count(blocks: u64) -> String {
    match blocks {
        1 => "1 item".to_owned(),
        blocks => format!("{blocks} items"),
    }
}

pub(crate) fn amount(blocks: u64, bytes: u64) -> String {
    match bytes {
        0 => count(blocks),
        bytes => format!("{}, {}", count(blocks), bytes_label(bytes)),
    }
}

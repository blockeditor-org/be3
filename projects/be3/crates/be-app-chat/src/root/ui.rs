use be_type_image::BlobFile as _;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use be_sdk_beui::be_block_content::be_block_model::BlockRef;
use be_sdk_beui::be_block_content::{Along, SettingsLayer, Signer};
use be_sdk_beui::be_sdk_ui::BlockTypes;
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::accesskit::{Node, Role};
use be_sdk_beui::beui::datetime::{Date, DateTime, HourCycle};
use be_sdk_beui::beui::icons::{
    Glyph, ICON_ARROW_DOWN, ICON_ARROW_UP, ICON_CHECK, ICON_EYE, ICON_HEART, ICON_LOCK,
    ICON_PAPERCLIP, ICON_PARTY_POPPER, ICON_SEND, ICON_THUMBS_UP, ICON_X,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{
    BlockFilter, BlockQuery, ChildTarget, ContentProjection, Editor, EditorExt, KeptEdit, KindTile,
    LayeredSettings, LiveExt, OpenRequest, PickedFile, block_icon_color, utc_offset,
    watch_block_label,
};
use message::{MessageRow, RunHead};

use be_type_chat::{ChatContent, ChatEntry, ChatLog, ChatReads, Shown};
use beui::{Align, Align2, Direction, Justify, KeptClear, Overflow, ScrollPosition, TextAlign};
use uuid::Uuid;

mod message;

type Chat = ContentProjection<ChatContent>;

/// The reactions offered, each a Lucide icon by name (what a reaction stores) and what it
/// says.
pub const REACTIONS: [(&str, Glyph, &str); 5] = [
    ("thumbs-up", ICON_THUMBS_UP, "Thumbs up"),
    ("heart", ICON_HEART, "Heart"),
    ("party-popper", ICON_PARTY_POPPER, "Celebrate"),
    ("eye", ICON_EYE, "Seen"),
    ("check", ICON_CHECK, "Done"),
];

/// How many entries of the chat's log a read asks for: the newest as the editor opens, and
/// each earlier page as the person asks for it.
const PAGE: u64 = 100;

/// A row of the chat: a message in the log, by its place; one this device sent that waits for
/// the server, by its entry's id; or one the server refused, by its place among those.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum RowKey {
    Logged(u64),
    /// A message of the history an import brought, by its place in the block it was written in.
    History(u64),
    Kept(Uuid),
    Refused(u64),
}

/// What the log shows, from the top down: each message on its own, as what stands over one comes
/// and goes with what is before it.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Line {
    /// The day and the run that start with a message, `parted` where that is for the messages
    /// missing before it: read, they may take it over.
    Head {
        key: RowKey,
        parted: bool,
    },
    Message(RowKey),
    /// Messages not loaded between those shown, by the first place of them, which stays as
    /// they are read from the last on.
    Gap(u64),
}

impl std::fmt::Display for RowKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Logged(seq) => write!(formatter, "{seq}"),
            Self::History(seq) => write!(formatter, "history.{seq}"),
            Self::Kept(id) => write!(formatter, "kept.{id}"),
            Self::Refused(token) => write!(formatter, "refused.{token}"),
        }
    }
}

/// Where a row's message is.
#[derive(Clone, Debug, PartialEq)]
enum State {
    /// In the log, with who signed what it shows (`Shown::signer`).
    Logged(Signer),
    /// Deleted by its author, with a deletion whose key is worth saying: an old one, or one
    /// that changed. Deleted with a trusted key, a message shows no row.
    Deleted(Signer),
    /// Redacted by someone other than its author (a manager, the server).
    Removed,
    /// Waits on this device for the server.
    Sending,
    /// The server refused it, saying why: the token of the append that sent it.
    NotSent(String, u64),
}

/// What a message row shows, read from the log in one pass per change, so a row updates only
/// when what it shows changed.
#[derive(Clone, Debug, PartialEq)]
struct Row {
    author: Uuid,
    mine: bool,
    /// When it says it was written, or, removed, when the server took it.
    at: i64,
    /// When the server took it, for a message that arrived well after its claimed time: it was
    /// written offline.
    arrived: Option<i64>,
    /// Where it stands among the rows (`in_runs`).
    spot: Spot,
    body: String,
    edited: bool,
    reply: Option<Quote>,
    reactions: Vec<Reacted>,
    /// The blocks sent with it.
    attachments: Vec<Uuid>,
    state: State,
    /// What this account did to it that the server refused (deletions, edits, reactions): what
    /// to say of them all, and the tokens of their appends, to dismiss together.
    undone: Option<(String, Vec<u64>)>,
}

/// What a row shows for where it stands.
#[derive(Clone, Debug, Default, PartialEq)]
struct Spot {
    /// The day it is the first message of.
    day: Option<String>,
    /// Its clock time, with the date where that is not the day it stands under.
    time: String,
    /// That it was sent offline, and when it arrived.
    arrived: Option<String>,
}

/// How long a run of one author's messages may be quiet.
const QUIET: i64 = 5 * 60 * 1000;

impl RowKey {
    /// Whether it stands before the messages missing in `gap`.
    fn is_before(self, gap: &Range<u64>) -> bool {
        matches!(self, Self::Logged(seq) if seq < gap.end)
    }
}

/// Parts `rows` into days and runs: messages in a row by one author, with the same to say of who
/// signed them and when they came, none of them long after the one before. Answers the lines they
/// show in, with the messages missing in `gaps`, and before the first of them where `older` ones are.
fn in_runs(rows: &mut [(RowKey, Row)], older: bool, gaps: &[Range<u64>], today: i64) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut under = None;
    let mut gaps = gaps.iter().peekable();
    for index in 0..rows.len() {
        let (before, from) = rows.split_at_mut(index);
        let (key, row) = &mut from[0];
        // A message that came late stands under the day it came in.
        let day = local_date(row.at).max(under.unwrap_or(i64::MIN));
        let new_day = under != Some(day);
        under = Some(day);
        let mut parted = older && index == 0;
        while let Some(gap) = gaps.next_if(|gap| !key.is_before(gap)) {
            lines.push(Line::Gap(gap.start));
            parted = true;
        }
        let heads = new_day || parted || !before.last().is_some_and(|(_, last)| row.follows(last));
        if heads {
            lines.push(Line::Head { key: *key, parted });
        }
        lines.push(Line::Message(*key));
        row.spot = Spot {
            day: new_day.then(|| day_name(day, today)),
            time: time(row.at, day),
            arrived: row
                .arrived
                .map(|arrival| format!("sent offline, arrived {}", time(arrival, day))),
        };
    }
    lines.extend(gaps.map(|gap| Line::Gap(gap.start)));
    lines
}

impl Row {
    fn follows(&self, last: &Self) -> bool {
        self.author == last.author
            && self.state.said() == last.state.said()
            && self.arrived == last.arrived
            && (self.at - last.at).abs() <= QUIET
    }
}

impl State {
    /// What there is to say of who signed it, for a key that is not simply trusted, and the
    /// colour that says it.
    fn said(&self) -> Option<(&'static str, TextColor)> {
        let deleted = matches!(self, Self::Deleted(_));
        match self {
            Self::Logged(signer) | Self::Deleted(signer) => match signer {
                Signer::Unverified => Some((NOT_VERIFIED, TextColor::Muted)),
                Signer::Changed => Some(("key changed", TextColor::Warning)),
                Signer::Replaced if deleted => {
                    Some(("deleted with an old key", TextColor::Warning))
                }
                Signer::Replaced => Some(("sent with an old key", TextColor::Warning)),
                Signer::Bad => Some(("forged", TextColor::Danger)),
                _ => None,
            },
            Self::Removed | Self::Sending | Self::NotSent(..) => None,
        }
    }
}

const NOT_VERIFIED: &str = "not verified";

#[derive(Clone, Debug, PartialEq)]
struct Reacted {
    reaction: String,
    count: usize,
    mine: bool,
}

/// How long after its claimed time a message must arrive to show as sent offline: past the
/// clock drift between a device and the server, and a slow connection's delay.
const OFFLINE_AFTER: i64 = 5 * 60 * 1000;

/// What a reply quotes: its author and the start of what it said, or that it was deleted.
#[derive(Clone, Debug, PartialEq)]
enum Quote {
    Message(Uuid, String),
    Deleted,
}

/// What the chat calls each account: "You", or a member by the name the host gives
/// (`Editor::members`): its contact card's, or the one the server gave, which the line over its
/// run marks "unverified name" and a quote or "Replying to" with "(unverified name)" after it. An
/// account the host has not named (before it answers, offline, or one that may no longer view the
/// chat) shows as "Member" and its account's first digits.
#[derive(Clone, Copy)]
struct Names {
    me: Uuid,
    members: Memo<HashMap<Uuid, (String, bool)>>,
}

impl Names {
    fn new(editor: Editor, me: Uuid) -> Self {
        let members = editor.members().signal();
        Self {
            me,
            members: create_memo(move || {
                members
                    .get()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|member| !member.name.is_empty())
                    .map(|member| (member.account, (member.name, member.verified)))
                    .collect()
            }),
        }
    }

    fn name(&self, account: Uuid) -> String {
        if account == self.me {
            return "You".to_owned();
        }
        self.members.with(|members| match members.get(&account) {
            Some((name, _)) => name.clone(),
            None => format!("Member {}", &account.simple().to_string()[..4]),
        })
    }

    /// Whether `account` is named by what the server says rather than a contact card.
    fn unverified(&self, account: Uuid) -> bool {
        account != self.me
            && self
                .members
                .with(|members| members.get(&account).is_some_and(|(_, verified)| !verified))
    }

    /// The name a line of text calls `account` by, as a reply's quote and the composer's
    /// "Replying to" do: a name the server gave says so in it, as no caption follows it there.
    fn inline(&self, account: Uuid) -> String {
        let name = self.name(account);
        match self.unverified(account) {
            true => format!("{name} (unverified name)"),
            false => name,
        }
    }

    fn quote(&self, quote: &Quote) -> String {
        match quote {
            Quote::Message(author, excerpt) => format!("{}: {excerpt}", self.inline(*author)),
            Quote::Deleted => "A deleted message".to_owned(),
        }
    }
}

/// What the person is doing in the editor: none of it is in the block until it is sent.
#[derive(Clone, Copy)]
struct Composer {
    draft: Signal<String>,
    /// The message replied to, by its place.
    replying: Signal<Option<u64>>,
    editing: Signal<Option<u64>>,
    /// Whether the keyboard is in the draft, or asked to be.
    writing: Signal<bool>,
    /// The blocks to send with the next message.
    attaching: Signal<Vec<Pending>>,
}

impl Composer {
    fn reply(&self, seq: u64) {
        self.end_edit();
        self.replying.set(Some(seq));
        self.writing.set(true);
    }

    fn edit(&self, seq: u64, body: String) {
        self.replying.set(None);
        self.editing.set(Some(seq));
        self.draft.set(body);
        self.writing.set(true);
    }

    fn end_edit(&self) {
        if self.editing.get_untracked().is_some() {
            self.editing.set(None);
            self.draft.set(String::new());
        }
    }
}

/// A block the draft carries (projects/be3/decisions/chat_attachments_are_references.md): an existing block
/// by reference, where it is, or one made for the draft (in the picker, or a pasted image) as a
/// child of the chat.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pending {
    id: Uuid,
    block_type: Uuid,
    made: bool,
}

/// The type of each block the chat's messages may carry, by id, with whether it is the chat's
/// child: its children and what it references. One missing is one this account cannot read.
type Attached = Memo<HashMap<Uuid, (Uuid, bool)>>;

fn attached(editor: Editor, block: Uuid) -> Attached {
    let children = editor.blocks(BlockQuery::Children(block));
    let references = editor.blocks(BlockQuery::References(block));
    let found = create_signal(HashMap::new());
    create_binding(move || {
        let mut known = HashMap::new();
        if let Ok(blocks) = references.get() {
            known.extend(
                blocks
                    .into_iter()
                    .map(|info| (info.id, (info.block_type, false))),
            );
        }
        if let Ok(blocks) = children.get() {
            known.extend(
                blocks
                    .into_iter()
                    .map(|info| (info.id, (info.block_type, true))),
            );
        }
        found.set(known);
    });
    create_memo(move || found.get())
}

/// Picks a block to send with the next message: an existing one is referenced where it is, and
/// one made in the picker is made in the chat.
fn attach(editor: Editor, chat: Chat, me: Uuid, composer: Composer, anchor: NodeRef) {
    editor.pick_block(BlockFilter::default(), anchor, move |picked| {
        let block_type = picked.block_type;
        match picked.linked {
            true => pend(
                composer,
                Pending {
                    id: picked.block_id,
                    block_type,
                    made: false,
                },
            ),
            false => draft_made(chat, me, composer, picked.block_id, block_type),
        }
    });
}

fn pend(composer: Composer, pending: Pending) {
    composer.attaching.update(|attaching| {
        if !attaching.iter().any(|held| held.id == pending.id) {
            attaching.push(pending);
        }
    });
}

/// Lists a block made in the chat as a draft of `me`'s next message (`ChatContent::make_draft`),
/// which keeps it the chat's child until a message carries it, and attaches it.
fn draft_made(chat: Chat, me: Uuid, composer: Composer, id: Uuid, block_type: Uuid) {
    if let Ok(draft) = chat.read(|content| content.make_draft(id, me, now())) {
        chat.operate(draft);
    }
    pend(
        composer,
        Pending {
            id,
            block_type,
            made: true,
        },
    );
}

/// An image pasted into the composer becomes a child of the chat, attached to the draft.
fn paste_image(editor: Editor, chat: Chat, me: Uuid, composer: Composer, file: PickedFile) {
    let image = be_type_image::ImageFile::from_file(file.name, file.data);
    let id = editor.create(&image, editor.here());
    draft_made(
        chat,
        me,
        composer,
        id,
        <be_type_image::ImageContent as be_sdk_beui::be_block_content::BlockContent>::CONTENT_TYPE,
    );
}

/// Takes a block made for the draft out of the chat, which deletes it: only while it is still
/// one of the chat's children and still a draft, so a block moved elsewhere since, or one a
/// message carries, is left alone. A referenced block is never deleted.
fn drop_made(chat: Chat, attached: Attached, pending: Pending) {
    let child = attached
        .with_untracked(|attached| attached.get(&pending.id).is_some_and(|(_, child)| *child));
    if !pending.made || !child {
        return;
    }
    if let Ok(Some(dropped)) = chat.read(|content| content.drop_draft(pending.id)) {
        chat.operate(dropped);
    }
}

/// A block sent with a message: its icon and name as a link that opens it, or a lock and "No
/// access" for a block this account cannot read.
#[component]
fn Attachment(editor: Editor, attached: Attached, id: Uuid) -> NodeId {
    let target = create_memo(move || {
        attached.with(|attached| {
            attached
                .get(&id)
                .map(|(block_type, _)| ChildTarget::new(id, *block_type))
        })
    });
    let shown = watch_block_label(editor, target);
    let name = create_memo(move || shown.with(|shown| shown.name.clone()));
    let open = move || {
        if let Some(target) = target.get_untracked() {
            editor.open(OpenRequest::of(target.id, target.block_type));
        }
    };
    view! {
        <List spacing=Space::None>
            <Show
                value={move || target.with(Option::is_some)}
                fallback={|| view! {
                    <NoAccess />
                }}
            >
                <TextButton
                    label={name}
                    glyph={move || shown.with(|shown| shown.glyph)}
                    on_click={open}
                />
            </Show>
        </List>
    }
}

/// An attachment this account cannot read: not a button, since it would open nothing.
#[component]
fn NoAccess() -> NodeId {
    component_accessibility(create_memo(|| {
        let mut node = Node::new(Role::Label);
        node.set_label("An attached block you have no access to");
        node
    }));
    view! {
        <Text style=TextStyle::CAPTION>
            <Icon glyph=ICON_LOCK />
            " No access"
        </Text>
    }
}

/// A block the draft carries, with its type's icon, its name and the button that takes it out.
#[component]
fn PendingChip(editor: Editor, pending: Pending, on_remove: Callback<()>) -> NodeId {
    let id = pending.id;
    let target = create_memo(move || Some(ChildTarget::new(id, pending.block_type)));
    let shown = watch_block_label(editor, target);
    let name = create_memo(move || shown.with(|shown| shown.name.clone()));
    let theme = use_theme();
    // A block made for the draft is not listed by the chat until it is sent: its type's icon,
    // not a deleted block's.
    let kind = create_memo(move || {
        let types = editor.block_types().get();
        (
            types.icon(pending.block_type),
            types.color(pending.block_type),
        )
    });
    let made = pending.made;
    view! {
        <List
            direction=Direction::Horizontal
            align=Align::Center
            spacing=Space::Xs
            @test_id={format!("chat.attaching.{id}")}
        >
            <ListItem shrink=1.0>
                <Text overflow=Overflow::Ellipsis>
                    <Icon
                        glyph={move || kind.get().0}
                        color={move || block_icon_color(&theme, kind.get().1)}
                    />
                    " "
                    {name}
                    <Span size=TextSize::Detail color=TextColor::Muted>
                        {made.then_some("  New").unwrap_or_default()}
                    </Span>
                </Text>
            </ListItem>
            <Toolbar>||
                <Button
                    label="Remove the attachment"
                    glyph=ICON_X
                    icon_only=true
                    @test_id={format!("chat.attaching.{id}.remove")}
                    on_click={on_remove}
                />
            </Toolbar>
        </List>
    }
}

/// What the draft is, other than a new message: one quiet line over it, and a cross that ends it.
#[component]
fn DraftLine(
    children: Child,
    cancel: &'static str,
    cancel_id: &'static str,
    on_cancel: Callback<()>,
) -> NodeId {
    view! {
        <RowWithControls
            controls={move || view! {
                <Button
                    label={cancel}
                    glyph=ICON_X
                    icon_only=true
                    @test_id={cancel_id}
                    on_click={on_cancel}
                />
            }}
        >
            <Frame align={Align2::new(Align::Stretch, Align::Center)}>{children}</Frame>
        </RowWithControls>
    }
}

/// A thin line across the log with what starts there in its middle.
#[component]
fn LogLine(label: Prop<String>) -> NodeId {
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
            <ListItem grow=1.0>
                <Separator />
            </ListItem>
            <Text style=TextStyle::CAPTION>{label}</Text>
            <ListItem grow=1.0>
                <Separator />
            </ListItem>
        </List>
    }
}

/// Reads the last page of the places missing from what the chat holds of its log, `missing` as it
/// is pressed, before the row it stands over, and says where it could not.
#[component]
fn EarlierMessages(chat: Chat, id: String, missing: Memo<Option<Range<u64>>>) -> NodeId {
    let failed = create_memo(move || {
        missing.with(|missing| {
            missing
                .as_ref()
                .is_some_and(|places| chat.log_page_unread(places))
        })
    });
    let ask = move || {
        if let Some(missing) = missing.get_untracked() {
            let from = missing.end.saturating_sub(PAGE).max(missing.start);
            chat.read_log(Some(from), (missing.end - from) as u32);
        }
    };
    view! {
        <Frame padding=LINE_PADDING>
            <List
                direction=Direction::Horizontal
                align=Align::Center
                justify=Justify::Center
                spacing=Space::Md
                wrap=true
            >
                <TextButton
                    label="Earlier messages"
                    glyph=ICON_ARROW_UP
                    size=TextSize::Detail
                    @test_id={id}
                    on_click={ask}
                />
                <Show value={failed}>
                    <Text style=TextStyle::CAPTION>"The messages couldn't be loaded"</Text>
                </Show>
            </List>
        </Frame>
    }
}

/// Beside the rows, which have room of their own around what they say.
const LOG_PADDING: Padding = Padding::symmetric(Space::Sm, Space::Md);
/// Around a line of the log that is no message.
const LINE_PADDING: Padding = Padding::symmetric(Space::Md, Space::Sm);

#[component]
// A view! prop takes its own closure: a reference to the function does not live long enough.
#[allow(clippy::redundant_closure)]
pub fn Chat(editor: Editor) -> NodeId {
    let chat: Chat = editor.content_signal::<ChatContent>(editor.block_id());
    let me = editor.account_id();
    let names = Names::new(editor, me);
    let block = editor.block_id();
    // The log as this editor holds it, folded; and what this device sent that the server has
    // not taken yet, or refused.
    let log = create_memo(move || chat.with_log(|items| ChatLog::of(items)));
    let kept = create_memo(move || {
        chat.with_kept(|kept| {
            kept.map(|(id, bytes)| (id, bytes.to_vec()))
                .collect::<Vec<_>>()
        })
    });
    let refused = create_memo(move || {
        chat.with_refused(|refused| {
            refused
                .map(|(token, bytes, why)| (token, bytes.to_vec(), why.to_owned()))
                .collect::<Vec<_>>()
        })
    });
    let first = create_memo(move || chat.with_log(|items| items.next().map(|item| item.seq)));
    // The newest page as the chat opens.
    let asked = std::cell::Cell::new(false);
    create_effect(move || {
        if chat.ready().is_ok() && !asked.replace(true) {
            untrack(|| chat.read_log(None, PAGE as u32));
        }
    });
    let older = create_memo(move || first.get().filter(|first| *first > 0).map(|first| 0..first));
    let has_older = create_memo(move || older.with(Option::is_some));
    // What came each time this device was away longer than a page, between what it held and what
    // was then the newest.
    let gaps = create_memo(move || chat.log_gaps());

    let rows: KeyedStore<RowKey, Row> = KeyedStore::new();
    let lines = create_signal(Vec::new());
    create_effect(move || {
        let today = local_date(now());
        let mut list = Vec::new();
        // What the server refused of what this account did to a message shows on its row.
        // Several on one message say so in one caption, in the order they were refused.
        let mut undone: HashMap<u64, (String, Vec<u64>)> = HashMap::new();
        refused.with(|refused| {
            for (token, bytes, why) in refused {
                let (message, done) = match ChatEntry::decode(bytes) {
                    Some(ChatEntry::Delete { message, .. }) => (message, "Not deleted"),
                    Some(ChatEntry::Edit { message, .. }) => (message, "Edit not saved"),
                    Some(ChatEntry::React { message, .. }) => (message, "Reaction not saved"),
                    Some(ChatEntry::Message { .. }) | None => continue,
                };
                let said = format!("{done}: {why}");
                let (text, tokens) = undone.entry(message).or_default();
                if !text.is_empty() {
                    text.push_str("; ");
                }
                text.push_str(&said);
                tokens.push(*token);
            }
        });
        log.with(|log| {
            list.extend(log.messages().filter_map(|shown| {
                let mut row = row(log, shown, me)?;
                row.undone = undone.get(&shown.seq).cloned();
                Some((RowKey::Logged(shown.seq), row))
            }));
            kept.with(|kept| {
                list.extend(kept.iter().filter_map(|(id, bytes)| {
                    let row = unsent_row(log, bytes, me, State::Sending)?;
                    Some((RowKey::Kept(*id), row))
                }));
            });
            refused.with(|refused| {
                list.extend(
                    refused
                        .iter()
                        .filter_map(|(token, bytes, why)| {
                            unsent_row(log, bytes, me, State::NotSent(why.clone(), *token))
                        })
                        .enumerate()
                        .map(|(index, row)| (RowKey::Refused(index as u64), row)),
                );
            });
        });
        let shown = gaps.with(|gaps| in_runs(&mut list, has_older.get(), gaps, today));
        rows.reconcile_owned(list);
        lines.set(shown);
    });
    let ids = rows.keys();
    let empty = create_memo(move || ids.with(Vec::is_empty));
    // The history an import brought: read-only, as the file says it was written, with no
    // verdict on when (its times are the file's word).
    let history_rows: KeyedStore<RowKey, Row> = KeyedStore::new();
    let history_lines = create_signal(Vec::new());
    create_effect(move || {
        let today = local_date(now());
        let mut list: Vec<(RowKey, Row)> = log.with(|log| {
            let Some(history) = log.history() else {
                return Vec::new();
            };
            history
                .log
                .messages()
                .filter_map(|shown| {
                    let mut row = row(&history.log, shown, me)?;
                    row.arrived = None;
                    Some((RowKey::History(shown.seq), row))
                })
                .collect()
        });
        let shown = in_runs(&mut list, false, &[], today);
        history_rows.reconcile_owned(list);
        history_lines.set(shown);
    });
    let history_ids = history_rows.keys();
    let came = create_memo(move || {
        log.with(|log| (log.history()).map(|history| (history.importer, history.block)))
    });
    let has_history = create_memo(move || came.get().is_some());
    let history_heading = create_memo(move || match came.get() {
        Some((importer, block)) if block == editor.block_id() => {
            format!(
                "Added by {} from an account on one device",
                names.name(importer)
            )
        }
        Some((importer, _)) => format!("Imported by {} from an export", names.name(importer)),
        None => String::new(),
    });
    let unloaded = create_memo(move || chat.log_unread());
    let unloaded_title = create_memo(move || {
        let title = match chat.log_size() {
            Some(_) => "New messages can't be loaded now",
            None => "The messages can't be loaded now",
        };
        title.to_owned()
    });
    // Said only once the log was heard to hold none: until then its messages are on their way.
    let nothing =
        create_memo(move || empty.get() && !has_history.get() && chat.log_size().is_some());

    // What a message of this account's deleted carries is no longer listed once the deletion is
    // in the log, by whichever of its editors is open: a deletion the server refused unlists
    // nothing.
    create_effect(move || {
        let deleted: Vec<(Uuid, i64)> = log.with(|log| {
            log.messages()
                .filter(|shown| shown.author == me)
                .filter_map(|shown| Some((shown.id, shown.deleted?.0)))
                .collect()
        });
        for (id, time) in deleted {
            if let Ok(Some(unlisted)) = chat.read(|content| content.delete(id, me, time)) {
                untrack(|| chat.operate(unlisted));
            }
        }
    });
    // What a message of this account's carries is listed as the message's once its entry has an
    // id (`ChatContent::send`): in the log, or waiting on the device. One sent by an editor that
    // closed before its append was answered is listed by the next one open.
    create_effect(move || {
        let Ok(drafts) = chat.read(|content| content.drafts_of(me)) else {
            return;
        };
        if drafts.is_empty() {
            return;
        }
        let drafted = |attachments: &[BlockRef]| {
            attachments
                .iter()
                .any(|attachment| drafts.contains(&attachment.0))
        };
        let mut sent: Vec<(Uuid, i64, Vec<BlockRef>)> = log.with(|log| {
            log.messages()
                .filter(|shown| shown.author == me && drafted(&shown.attachments))
                .map(|shown| (shown.id, shown.time, shown.attachments.clone()))
                .collect()
        });
        chat.with_kept(|kept| {
            for (id, bytes) in kept {
                if let Some(ChatEntry::Message {
                    time, attachments, ..
                }) = ChatEntry::decode(bytes)
                    && drafted(&attachments)
                {
                    sent.push((id, time, attachments));
                }
            }
        });
        for (id, time, attachments) in sent {
            if let Ok(Some(edit)) = chat.read(|content| content.send(id, me, time, &attachments)) {
                untrack(|| chat.operate(edit));
            }
        }
    });

    let composer = Composer {
        draft: create_signal(String::new()),
        replying: create_signal(None),
        editing: create_signal(None),
        writing: create_signal(false),
        attaching: create_signal(Vec::new()),
    };
    let attached = attached(editor, block);
    let attach_button = NodeRef::new();
    let attaching_ids = create_memo(move || {
        composer.attaching.with(|attaching| {
            attaching
                .iter()
                .map(|pending| pending.id)
                .collect::<Vec<_>>()
        })
    });
    let has_attaching = create_memo(move || composer.attaching.with(|ids| !ids.is_empty()));
    let makes_children = create_memo(move || {
        composer
            .attaching
            .with(|attaching| attaching.iter().any(|pending| pending.made))
    });
    // The blocks this account made for a draft are the chat's drafts (`drafts_of`): they come
    // back when the editor opens again, and leave the composer once something else takes them
    // out of the chat (a move, a delete in the files pane, a send from another device).
    let restored = std::cell::Cell::new(false);
    create_effect(move || {
        chat.track();
        let Ok(drafted) = chat.read(|content| content.drafts_of(me)) else {
            return;
        };
        let types = attached.get();
        let restoring = !restored.replace(true);
        let mut attaching = composer.attaching.get_untracked();
        let before = attaching.clone();
        attaching.retain(|held| !held.made || drafted.contains(&held.id));
        if restoring {
            for id in drafted {
                if let Some((block_type, _)) = types.get(&id)
                    && !attaching.iter().any(|held| held.id == id)
                {
                    attaching.push(Pending {
                        id,
                        block_type: *block_type,
                        made: true,
                    });
                }
            }
        }
        if attaching != before {
            composer.attaching.set(attaching);
        }
    });
    let attaching_chip = move |id: Uuid| {
        let pending = composer
            .attaching
            .with_untracked(|attaching| attaching.iter().find(|held| held.id == id).copied());
        let Some(pending) = pending else {
            return view! {
                <Frame />
            };
        };
        let remove = move || {
            let mut removed = Vec::new();
            composer.attaching.update(|attaching| {
                removed = attaching
                    .iter()
                    .filter(|held| held.id == id)
                    .copied()
                    .collect();
                attaching.retain(|held| held.id != id);
            });
            for pending in removed {
                drop_made(chat, attached, pending);
            }
        };
        view! {
            <PendingChip editor pending on_remove={remove} />
        }
    };
    // A message replied to or being edited can be deleted or removed, here or elsewhere.
    create_effect(move || {
        log.with(|log| {
            let gone = |seq: Option<u64>| {
                seq.is_some_and(|seq| {
                    log.message(seq)
                        .is_none_or(|shown| shown.deleted.is_some() || shown.removed)
                })
            };
            if gone(composer.replying.get_untracked()) {
                composer.replying.set(None);
            }
            if gone(composer.editing.get_untracked()) {
                composer.end_edit();
            }
        });
    });
    let send = move || submit(chat, log, me, composer, attached);
    let scroll = ComponentRef::<ScrollApi>::new();
    let at_end = create_signal(true);
    let unread = unread_count(editor, chat, log, block, me, at_end);
    let replying = create_memo(move || {
        let seq = composer.replying.get()?;
        let (author, body) = log.with(|log| {
            log.message(seq).map(|shown| {
                (
                    shown.author,
                    excerpt(shown.body.as_deref().unwrap_or_default()),
                )
            })
        })?;
        Some(format!("Replying to {}: {body}", names.inline(author)))
    });
    let editing = create_memo(move || composer.editing.get().is_some());
    let sends = create_memo(move || {
        let written = composer.draft.with(|draft| !draft.trim().is_empty());
        written || has_attaching.get() && !editing.get()
    });
    // What the arrows go through, and where Tab lands before they did.
    let messages = create_memo(move || {
        let mut keys = history_ids.get();
        keys.extend(ids.get());
        keys
    });
    let newest = create_memo(move || messages.with(|keys| keys.last().copied()));

    let show = move |rows: KeyedStore<RowKey, Row>, line: Line| match line {
        Line::Head { key, parted } => {
            let row = rows.get(&key);
            view! {
                // What stays in its place as they are read is the message under it.
                <ListItem rows_missing={parted}>
                    <RunHead names key row />
                </ListItem>
            }
        }
        Line::Message(key) => {
            let row = rows.get(&key);
            view! {
                <ListItem>
                    <MessageRow chat={chat} editor me names key row composer log attached />
                </ListItem>
            }
        }
        Line::Gap(start) => {
            let missing = create_memo(move || {
                gaps.with(|gaps| gaps.iter().find(|gap| gap.start == start).cloned())
            });
            view! {
                <ListItem rows_missing=true>
                    <EarlierMessages chat={chat} id={format!("chat.gap.{start}")} missing />
                </ListItem>
            }
        }
    };

    let write = NodeRef::new();
    let page = view! {
        <List spacing=Space::None>
            <ListItem grow=1.0>
                <ToolRows keys={messages} first={newest} label="Messages">||
                    <Scroll
                        api={scroll}
                        follow_end=true
                        on_change={move |position: ScrollPosition| {
                            at_end.set(position.offset >= position.max_offset() - 1.0);
                        }}
                    >
                        <ListItem grow=1.0>
                            <Frame padding=LOG_PADDING>
                                <List spacing=Space::None>
                                    <Show value={nothing}>
                                        <ListItem grow=1.0>
                                            <EmptyState
                                                title="No messages yet"
                                                message="Say hello below."
                                                tile={view! {
                                                    <KindTile editor />
                                                }}
                                            />
                                        </ListItem>
                                    </Show>
                                    <Show value={has_older}>
                                        <ListItem rows_missing=true>
                                            <EarlierMessages
                                                chat={chat}
                                                id={"chat.older".to_owned()}
                                                missing={older}
                                            />
                                        </ListItem>
                                    </Show>
                                    <Show value={has_history}>
                                        <Frame padding=LINE_PADDING>
                                            <Text
                                                style=TextStyle::CAPTION
                                                align=TextAlign::Center
                                                @test_id={"chat.history"}
                                            >
                                                {history_heading}
                                            </Text>
                                        </Frame>
                                        <ForEach
                                            value={history_lines}
                                            view={move |line: Line| show(history_rows, line)}
                                        />
                                        <Frame padding=LINE_PADDING>
                                            <Separator />
                                        </Frame>
                                    </Show>
                                    <ForEach
                                        value={lines}
                                        view={move |line: Line| show(rows, line)}
                                    />
                                    <Show value={unloaded}>
                                        <EmptyState
                                            title={unloaded_title}
                                            message="They show here once they can be."
                                        />
                                    </Show>
                                </List>
                            </Frame>
                        </ListItem>
                    </Scroll>
                </ToolRows>
            </ListItem>
            <Frame @node_ref=&write padding={Padding::symmetric(Space::Lg, Space::Md)}>
                <List spacing=Space::Sm>
                    <Show
                        value={move || unread.get().filter(|count| *count > 0)}
                    >|count: ReadSignal<usize>|
                        <List
                            direction=Direction::Horizontal
                            justify=Justify::Center
                            spacing=Space::None
                        >
                            <TextButton
                                label={move || match count.get() {
                                    1 => "1 new message".to_owned(),
                                    count => format!("{count} new messages"),
                                }}
                                glyph=ICON_ARROW_DOWN
                                size=TextSize::Detail
                                @test_id={"chat.unread"}
                                on_click={move || scroll.get().scroll_to_end()}
                            />
                        </List>
                    </Show>
                    <Show value={replying}>|reply_label: ReadSignal<String>|
                        <DraftLine
                            cancel="Cancel the reply"
                            cancel_id="chat.reply.cancel"
                            on_cancel={move || composer.replying.set(None)}
                        >
                            <Text
                                style=TextStyle::CAPTION
                                overflow=Overflow::Ellipsis
                                @test_id={"chat.replying"}
                            >
                                {reply_label}
                            </Text>
                        </DraftLine>
                    </Show>
                    <Show value={editing}>
                        <DraftLine
                            cancel="Cancel the edit"
                            cancel_id="chat.edit.cancel"
                            on_cancel={move || composer.end_edit()}
                        >
                            <Text style=TextStyle::CAPTION>"Editing your message"</Text>
                        </DraftLine>
                    </Show>
                    <Show value={has_attaching}>
                        <List spacing=Space::Xs>
                            <List
                                direction=Direction::Horizontal
                                align=Align::Center
                                spacing=Space::Lg
                                wrap=true
                            >
                                <ForEach value={attaching_ids} view={attaching_chip} />
                            </List>
                            <Show value={makes_children}>
                                <Text style=TextStyle::CAPTION>
                                    "What is made here is part of the chat: everyone in it can open it."
                                </Text>
                            </Show>
                        </List>
                    </Show>
                    <TextInput
                        value={composer.draft}
                        placeholder="Message"
                        label="Message"
                        lines=6
                        focused={composer.writing}
                        leading={move || view! {
                            <Button
                                label="Attach a block"
                                glyph=ICON_PAPERCLIP
                                icon_only=true
                                disabled={editing}
                                @node_ref={&attach_button}
                                @test_id={"chat.attach"}
                                on_click={move || attach(editor, chat, me, composer, attach_button)}
                            />
                        }}
                        trailing={move || view! {
                            <Button
                                label={move || match editing.get() {
                                    true => "Save".to_owned(),
                                    false => "Send".to_owned(),
                                }}
                                glyph=ICON_SEND
                                icon_only=true
                                role={move || match sends.get() {
                                    true => ButtonRole::Primary,
                                    false => ButtonRole::Secondary,
                                }}
                                disabled={move || !sends.get()}
                                @test_id={"chat.send"}
                                on_click={move || send()}
                            />
                        }}
                        @test_id={"chat.draft"}
                        on_submit={move |_| send()}
                        on_focus_change={composer.writing}
                        on_image_paste={move |file: PickedFile| paste_image(editor, chat, me, composer, file)}
                    />
                </List>
            </Frame>
        </List>
    };
    keep_clear(write.get(), KeptClear::Control);
    page
}

/// How many messages others sent since this account last read the chat, among the entries
/// this editor holds, none until its owner-only `ChatReads` loaded. Each device keeps its own
/// place there and the furthest counts, so every device the account uses agrees. The chat is
/// read while it is scrolled to its newest message, shown, and its own view has the keyboard: a
/// chat left open behind others, or beside the one being typed in, is not.
fn unread_count(
    editor: Editor,
    chat: Chat,
    log: Memo<ChatLog>,
    block: Uuid,
    me: Uuid,
    at_end: Signal<bool>,
) -> Memo<Option<usize>> {
    let reads = LayeredSettings::<ChatReads>::this_device(editor);
    let (read, ready) = (reads.effective(), reads.ready());
    let device = editor.client_id();
    let unread = create_memo(move || {
        if !ready.get() {
            return None;
        }
        let place = read.with(|reads| reads.place(block));
        Some(log.with(|log| log.unread(place, me)))
    });
    let shown = editor.visible().signal();
    let keyboard = editor.has_keyboard();
    create_effect(move || {
        let reading = at_end.get() && shown.get() && keyboard.get();
        if !reading || unread.get().unwrap_or_default() == 0 {
            return;
        }
        // Tracked, so a write the settings were not loaded for is made once they are.
        let place = read.with(|reads| reads.place(block));
        let Some(last) = untrack(|| chat.with_log(|items| items.last().map(|item| item.seq)))
        else {
            return;
        };
        if place.is_some_and(|place| place >= last) {
            return;
        }
        let edit: KeptEdit<ChatReads> = Rc::new(move |_| ChatReads::set_read(block, device, last));
        // Not yet loaded, it is written on the next change instead. Refused, the messages stay
        // unread: the person asked for nothing, so it is not told.
        let _ = reads.write_all(SettingsLayer::EveryDevice, &[edit]);
    });
    unread
}

/// The row of a message in the log, or none for one that shows no row: deleted by its author
/// with a key worth nothing to say about, or one no key this device holds opens. An entry
/// someone else redacted shows in its place, saying so.
fn row(log: &ChatLog, shown: &Shown, me: Uuid) -> Option<Row> {
    let mine = shown.author == me;
    if shown.removed {
        return Some(Row {
            author: shown.author,
            mine,
            at: shown.arrival,
            arrived: None,
            spot: Spot::default(),
            body: "Removed, not by its author".to_owned(),
            edited: false,
            reply: None,
            reactions: Vec::new(),
            attachments: Vec::new(),
            state: State::Removed,
            undone: None,
        });
    }
    if let Some((_, signer)) = shown.deleted {
        return matches!(signer, Signer::Changed | Signer::Replaced | Signer::Bad).then(|| Row {
            author: shown.author,
            mine,
            at: shown.time,
            arrived: None,
            spot: Spot::default(),
            body: "Message deleted".to_owned(),
            edited: false,
            reply: None,
            reactions: Vec::new(),
            attachments: Vec::new(),
            state: State::Deleted(signer),
            undone: None,
        });
    }
    let body = shown.body.clone()?;
    let reactions = shown
        .reactions
        .iter()
        .map(|(reaction, authors)| Reacted {
            reaction: reaction.clone(),
            count: authors.len(),
            mine: authors.contains(&me),
        })
        .collect();
    Some(Row {
        author: shown.author,
        mine,
        at: shown.time,
        arrived: (shown.arrival - shown.time > OFFLINE_AFTER).then_some(shown.arrival),
        spot: Spot::default(),
        body,
        edited: shown.edited,
        reply: shown.reply_to.map(|quoted| quote(log, quoted)),
        reactions,
        attachments: shown
            .attachments
            .iter()
            .map(|attachment| attachment.0)
            .collect(),
        state: State::Logged(shown.signer),
        undone: None,
    })
}

/// The row of a message this device sent that is not in the log: waiting for the server, or
/// refused. None for an entry that is no message (an edit, a reaction), which shows no row.
fn unsent_row(log: &ChatLog, bytes: &[u8], me: Uuid, state: State) -> Option<Row> {
    let ChatEntry::Message {
        time: written,
        body,
        reply_to,
        attachments,
    } = ChatEntry::decode(bytes)?
    else {
        return None;
    };
    Some(Row {
        author: me,
        mine: true,
        at: written,
        arrived: None,
        spot: Spot::default(),
        body,
        edited: false,
        reply: reply_to.map(|quoted| quote(log, quoted)),
        reactions: Vec::new(),
        attachments: attachments.iter().map(|attachment| attachment.0).collect(),
        state,
        undone: None,
    })
}

fn quote(log: &ChatLog, quoted: u64) -> Quote {
    match log
        .message(quoted)
        .filter(|shown| shown.deleted.is_none())
        .and_then(|shown| Some((shown.author, shown.body.as_deref()?)))
    {
        Some((author, body)) => Quote::Message(author, excerpt(body)),
        None => Quote::Deleted,
    }
}

const SECONDS_PER_DAY: i64 = 86_400;

/// Seconds since the epoch in the device's time zone.
fn local_seconds(millis: i64) -> i64 {
    millis.div_euclid(1000) + i64::from(utc_offset())
}

/// The local day `millis` falls on, counted from the epoch.
fn local_date(millis: i64) -> i64 {
    local_seconds(millis).div_euclid(SECONDS_PER_DAY)
}

/// What a day is called, `today` being the day it is.
fn day_name(day: i64, today: i64) -> String {
    let date = Date::from_days(day);
    match today - day {
        0 => "Today".to_owned(),
        1 => "Yesterday".to_owned(),
        2..=6 => date.weekday().name().to_owned(),
        _ => date.label(),
    }
}

/// `millis` in local time, with its date unless that is `day`.
fn time(millis: i64, day: i64) -> String {
    let at = DateTime::from_unix(local_seconds(millis));
    let clock = at.time.format(HourCycle::H24);
    match local_date(millis) == day {
        true => clock,
        false => format!(
            "{} {} {} {clock}",
            at.date.day,
            &at.date.month_name()[..3],
            at.date.year
        ),
    }
}

fn excerpt(body: &str) -> String {
    const LONGEST: usize = 48;
    let line = body.lines().next().unwrap_or_default();
    match line.char_indices().nth(LONGEST) {
        Some((end, _)) => format!("{}…", &line[..end]),
        None => line.to_owned(),
    }
}

fn now() -> i64 {
    i64::try_from(wall_clock().as_millis()).unwrap_or(i64::MAX)
}

/// The longest body sent, well within what an entry carries.
const MAX_BODY_BYTES: usize = 32 * 1024;

/// A key for what a sent message announces, so a send made again tells once: the account and
/// a count of the sends this editor made, with the time.
fn announcement_key(me: Uuid, time: i64) -> String {
    thread_local! {
        static SENT: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    }
    let count = SENT.with(|sent| {
        sent.set(sent.get() + 1);
        sent.get()
    });
    format!("{}.{time}.{count}", me.simple())
}

/// Appends a message, which the host signs as the person's, telling the chat's members who
/// are away, and mentioning the author of the message it replies to. What it carries is listed
/// as the message's once its entry has an id.
fn send_message(chat: Chat, log: Memo<ChatLog>, me: Uuid, entry: ChatEntry) {
    let ChatEntry::Message { time, reply_to, .. } = &entry else {
        return;
    };
    let mentions: Vec<Uuid> = reply_to
        .and_then(|quoted| log.with_untracked(|log| log.message(quoted).map(|shown| shown.author)))
        .filter(|author| *author != me)
        .into_iter()
        .collect();
    let along = Along {
        announcement: entry.announcement(announcement_key(me, *time), mentions),
        redacts: None,
    };
    chat.append(entry.encode(), along);
}

/// Sends the draft, or saves the edit.
fn submit(chat: Chat, log: Memo<ChatLog>, me: Uuid, composer: Composer, attached: Attached) {
    let body = composer.draft.get_untracked().trim().to_owned();
    let editing = composer.editing.get_untracked();
    let pending = match editing {
        Some(_) => Vec::new(),
        None => composer.attaching.get_untracked(),
    };
    // A block made for it is carried only once it is one of the chat's children.
    let unready = pending.iter().any(|pending| {
        pending.made
            && !attached.with_untracked(|attached| {
                attached.get(&pending.id).is_some_and(|(_, child)| *child)
            })
    });
    if unready {
        return;
    }
    let attachments: Vec<BlockRef> = pending.iter().map(|pending| BlockRef(pending.id)).collect();
    if (body.is_empty() && attachments.is_empty()) || body.len() > MAX_BODY_BYTES {
        return;
    }
    match editing {
        Some(message) => {
            let edit = ChatEntry::Edit {
                message,
                time: now(),
                body,
            };
            chat.append(edit.encode(), Along::default());
            composer.editing.set(None);
        }
        None => {
            let message = ChatEntry::Message {
                time: now(),
                body,
                reply_to: composer.replying.get_untracked(),
                attachments,
            };
            send_message(chat, log, me, message);
            composer.replying.set(None);
            composer.attaching.set(Vec::new());
        }
    }
    composer.draft.set(String::new());
}

/// Deletes the message at `seq`: a deletion entry, which redacts the message once the server
/// takes it. What it carries is no longer listed once the deletion is in the log.
fn delete(chat: Chat, seq: u64) {
    let deletion = ChatEntry::Delete {
        message: seq,
        time: now(),
    };
    chat.append(
        deletion.encode(),
        Along {
            announcement: None,
            redacts: Some(seq),
        },
    );
}

/// Reacts to the message at `seq`, or takes `me`'s reaction back, which redacts the record that
/// kept it.
fn toggle_reaction(chat: Chat, log: Memo<ChatLog>, me: Uuid, seq: u64, reaction: &str) {
    let held = log.with_untracked(|log| log.reaction(seq, me, reaction));
    let kept = !held.is_some_and(|(_, kept)| kept);
    let redacts = held.filter(|(_, kept)| *kept).map(|(place, _)| place);
    let entry = ChatEntry::React {
        message: seq,
        reaction: reaction.to_owned(),
        kept,
        takes_back: redacts,
        time: now(),
    };
    chat.append(
        entry.encode(),
        Along {
            announcement: None,
            redacts,
        },
    );
}

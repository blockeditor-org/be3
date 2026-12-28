use be_sdk_beui::be_block::{ANYONE_INSIDE, EDIT_KINDS, SettingsContent, WORKSPACE_TYPE};
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::be_sdk_ui::BlockTypes;
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::icons::{ICON_EXTERNAL_LINK, ICON_TRASH};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{AccessLevel, AccessListing, BlockParent, BlockQuery, Editor, LiveExt, SetKind};
use beui::{Align, Direction};
use uuid::Uuid;

const NOTHING_HERE: &str = "Nothing is set here yet";
const NOTHING_HERE_ABOUT: &str = "Editors set what applies inside, such as a game world's hotbar.";
const ONLY_MANAGERS: &str = "Only the people who manage it change these.";
const ANYONE_INSIDE_LABEL: &str = "Anyone inside";
const MEMBERS_ONLY_LABEL: &str = "Members only";

pub(super) fn name_of(editor: Editor, block: Uuid) -> String {
    let types = editor.block_types().read();
    editor.blocks().info(block).read().map_or_else(
        || "a block you can't open".to_owned(),
        |info| info.label(types.as_ref()).name,
    )
}

fn kind_name(editor: Editor, kind: Uuid) -> String {
    editor
        .block_types()
        .read()
        .display_name(kind)
        .unwrap_or("Settings")
        .to_owned()
}

#[component]
pub(super) fn BlockSettingsView(editor: Editor, owner: Uuid) -> NodeId {
    let settings = editor.block_content::<SettingsContent>();
    let blocks = editor.blocks();
    let _watched = store((
        blocks.blocks(BlockQuery::Block(owner)),
        blocks.blocks(BlockQuery::Parents(owner)),
    ));
    let in_settings = settings.project(|settings| {
        settings
            .root()
            .kinds
            .iter()
            .map(|(kind, block)| (*kind, block.0))
            .collect::<Vec<_>>()
    });
    let here = create_memo(move || {
        let mut here: Vec<(Uuid, Uuid)> = EDIT_KINDS
            .iter()
            .filter_map(|kind| Some((*kind, editor.edit_kind(owner, *kind)?)))
            .collect();
        here.extend(in_settings.get());
        here
    });
    let kinds_here = create_memo(move || {
        here.get()
            .into_iter()
            .map(|(kind, _)| kind)
            .collect::<Vec<_>>()
    });
    let manages = create_memo(move || editor.blocks().access(owner).read().can_manage());
    let description = move || {
        let kind = match editor
            .blocks()
            .info(owner)
            .read()
            .is_some_and(|info| info.block_type == WORKSPACE_TYPE)
        {
            true => "workspace",
            false => "block",
        };
        let changed = match manages.get() {
            true => String::new(),
            false => format!(" {ONLY_MANAGERS}"),
        };
        format!(
            "What is set here applies to everything inside this {kind}, unless a block inside sets its own.{changed}"
        )
    };
    let parent = create_memo(move || {
        editor
            .blocks()
            .info(owner)
            .read()
            .and_then(|info| info.parent?.block())
    });
    let above = create_memo(move || {
        let Some(parent) = parent.get() else {
            return Vec::new();
        };
        let shown = kinds_here.get();
        editor.kinds_above(parent).with(|kinds| {
            kinds
                .iter()
                .filter(|(kind, _)| !shown.contains(kind))
                .map(|(kind, set)| (*kind, *set))
                .collect::<Vec<_>>()
        })
    });
    view! {
        <Page>
            <Section grouped=true title={move || name_of(editor, owner)} description={description}>
                <ForEach
                    value={here}
                    key={|(kind, _): &(Uuid, Uuid)| *kind}
                    fallback={|| view! {
                        <EmptyState title={NOTHING_HERE} message={NOTHING_HERE_ABOUT} />
                    }}
                >|entry: ReadSignal<(Uuid, Uuid)>| {
                    let kind = entry.with_untracked(|(kind, _)| *kind);
                    let block = create_memo(move || entry.with(|(_, block)| *block));
                    let changes = create_memo(move || match EDIT_KINDS.contains(&kind) {
                        true => editor.blocks().access(owner).read().can_edit(),
                        false => manages.get(),
                    });
                    view! {
                        <KindHere editor={editor} kind={kind} block={block} manages={changes} />
                    }
                }</ForEach>
            </Section>
            <Show value={move || !above.with(Vec::is_empty)}>
                <Section
                    grouped=true
                    title="From above"
                    description="Set on a folder or workspace this is inside. What is set here replaces it."
                >
                    <ForEach
                        value={above}
                        key={|(kind, _): &(Uuid, SetKind)| *kind}
                    >|entry: ReadSignal<(Uuid, SetKind)>| {
                        let kind = entry.with_untracked(|(kind, _)| *kind);
                        let set = create_memo(move || entry.with(|(_, set)| *set));
                        view! {
                            <KindAbove editor={editor} kind={kind} set={set} />
                        }
                    }</ForEach>
                </Section>
            </Show>
        </Page>
    }
}

#[component]
fn KindHere(editor: Editor, kind: Uuid, block: Memo<Uuid>, manages: Memo<bool>) -> NodeId {
    let open_inside = create_signal(None::<bool>);
    // Why the last choice did not take, to show on the row (offline, it needs the server).
    let refused = create_signal(String::new());
    create_effect(move || {
        if manages.get() {
            let block = block.get();
            let asked = untrack(|| editor.host().list_access(block));
            editor.then(asked, move |listed| {
                if let Ok(AccessListing { grants, .. }) = listed {
                    let open = grants.iter().any(|grant| {
                        grant.account == ANYONE_INSIDE
                            && grant.granted.is_some_and(|level| level.can_view())
                    });
                    open_inside.set(Some(open));
                }
            });
        }
    });
    let selected = create_memo(move || open_inside.get());
    let choose = move |chosen: Option<bool>| {
        let Some(open) = chosen else {
            return;
        };
        let block = block.get_untracked();
        let before = open_inside.get_untracked();
        open_inside.set(Some(open));
        refused.set(String::new());
        let level = match open {
            true => AccessLevel::View,
            false => AccessLevel::None,
        };
        editor.then(
            editor.host().set_access(block, ANYONE_INSIDE, level),
            move |set| {
                if let Err(failure) = set {
                    open_inside.set(before);
                    refused.set(failure.to_string());
                }
            },
        );
    };
    let open = move || editor.host().open_block(block.get_untracked(), kind);
    let remove = move || editor.clear_block_kind(editor.block_id(), kind);
    view! {
        <SettingsRow
            label={move || kind_name(editor, kind)}
            description={"Set here".to_owned()}
            note={refused}
        >||
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <Select
                    label="Who can read it"
                    options={view! {
                        <ChoiceItem value=true label={ANYONE_INSIDE_LABEL.to_owned()} />
                        <ChoiceItem value=false label={MEMBERS_ONLY_LABEL.to_owned()} />
                    }}
                    selected={Binding::new(selected, choose)}
                    disabled={move || !manages.get() || open_inside.get().is_none()}
                    @test_id={format!("settings.kind.{kind}.visibility")}
                />
                <Button
                    icon_only=true
                    glyph=ICON_EXTERNAL_LINK
                    label="Open"
                    @test_id={format!("settings.kind.{kind}.open")}
                    on_click={open}
                />
                <Button
                    icon_only=true
                    glyph=ICON_TRASH
                    label="Remove"
                    disabled={move || !manages.get()}
                    @test_id={format!("settings.kind.{kind}.remove")}
                    on_click={remove}
                />
            </List>
        </SettingsRow>
    }
}

#[component]
fn KindAbove(editor: Editor, kind: Uuid, set: Memo<SetKind>) -> NodeId {
    let source = move || format!("Set in {}", name_of(editor, set.get().owner));
    let open = move || {
        let set = set.get_untracked();
        match EDIT_KINDS.contains(&kind) {
            true => editor.host().open_block(set.block, kind),
            false => editor
                .host()
                .open_block(set.settings, SettingsContent::CONTENT_TYPE),
        }
    };
    view! {
        <SettingsRow label={move || kind_name(editor, kind)} description={source}>||
            <Button
                label="Open its settings"
                @test_id={format!("settings.above.{kind}.open")}
                on_click={open}
            />
        </SettingsRow>
    }
}

pub(super) fn open_settings_of(editor: Editor, owner: Uuid) {
    if let Some(settings) = editor.ensure_settings_block(owner) {
        editor
            .host()
            .open_block(settings, SettingsContent::CONTENT_TYPE);
    }
}

pub(super) fn is_block_settings(editor: Editor, block: Uuid) -> Option<Option<Uuid>> {
    let info = editor.blocks().info(block).read()?;
    Some(match info.parent {
        Some(BlockParent::Block(owner)) if info.block_type == SettingsContent::CONTENT_TYPE => {
            Some(owner)
        }
        _ => None,
    })
}

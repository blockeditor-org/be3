use be_block_input::InputSettingsContent;
use be_sdk_beui::be_block::settings::{Settings, SettingsProfile};
use be_sdk_beui::be_block::{
    DisplaySettings, DisplaySettingsContent, OfflineSettings, OfflineSettingsContent,
    SettingsContent, SettingsProfileContent, TagsContent, WORKSPACE_TYPE,
};
use be_sdk_beui::be_block_content::{BlockContent, LiveEdit};
use be_sdk_beui::beui::icons::Glyph;
use be_sdk_beui::beui::icons::{
    ICON_BUILDING, ICON_CLOUD_OFF, ICON_COLUMNS_3, ICON_FOLDER_COG, ICON_HARD_DRIVE, ICON_KEYBOARD,
    ICON_LAYOUT_GRID, ICON_MONITOR, ICON_MONITOR_SMARTPHONE, ICON_PLUS, ICON_TAG,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{NodeId, TextAlign};
use be_sdk_beui::root_settings::{SETTINGS_LOST, SettingsGraph as _, is_own_settings};
use be_sdk_beui::{
    BlockParent, BlockQuery, ContentProjection, Editor, FailedPane, LayeredSettings, LiveExt,
    LoadingPane, PreferenceSourcesWatch, PushDevice, PushDeviceWatch,
};
use be_type_settings::EditorSettingsContent;
use uuid::Uuid;

use super::block;
use super::setup::{
    DeviceSection, DeviceSetup, DifferencesSection, SET_UP, SET_UP_CAPTION, SetUpDone,
};
use super::{DEVICES_EDITOR, ORGANIZATION_EDITOR, STORAGE_EDITOR};

const ROW_SPACING: Space = Space::Xs2;
const CARD_PADDING: Space = Space::Sm;

const NOT_OURS: &str = "These settings belong to another account. This device never uses them, and they stay as they are.";
const ONLY_YOURS: &str = "Your organization's administrators can recover your settings, except those only you can read, such as an app's key for another service. If you lose your recovery phrase, those are lost.";

trait Layer: LiveEdit + Clone + Default + 'static {
    fn kind(&self, kind: Uuid) -> Option<Uuid>;
    fn set_kind(kind: Uuid, block: Uuid) -> Self::Op;
}

impl Layer for SettingsContent {
    fn kind(&self, kind: Uuid) -> Option<Uuid> {
        self.root().kind(kind)
    }

    fn set_kind(kind: Uuid, block: Uuid) -> Self::Op {
        Settings::set_kind(kind, block)
    }
}

impl Layer for SettingsProfileContent {
    fn kind(&self, kind: Uuid) -> Option<Uuid> {
        self.root().kind(kind)
    }

    fn set_kind(kind: Uuid, block: Uuid) -> Self::Op {
        SettingsProfile::set_kind(kind, block)
    }
}

#[component]
pub fn SettingsView(editor: Editor) -> NodeId {
    let settings = editor.block_content::<SettingsContent>();
    let block = editor.block_id();
    let ours = create_memo(move || is_own_settings(&editor, block));
    let own = create_memo(move || ours.get() == Some(true));
    let blocked = blocked(editor, settings, own);
    let blocks = editor.blocks();
    let roots = store(blocks.blocks(BlockQuery::Roots));
    let _children = store(blocks.blocks(BlockQuery::Children(block)));
    let shown = page_shown(editor, settings);
    let push_device = editor.watch::<PushDeviceWatch>();
    let display = LayeredSettings::<DisplaySettings>::this_device(editor).effective();
    let sources = editor.watch::<PreferenceSourcesWatch>();
    let kept_offline = kept_offline(editor);
    let summary = move |link: Link| match link {
        Link::Display if own.get() => Some(display.with(|display| {
            let theme = display
                .theme
                .unwrap_or_else(|| sources.get().system.resolve().theme);
            format!("{} · {}%", theme.name(), display.scale_percent())
        })),
        Link::Offline => Some(kept_offline.get()),
        _ => None,
    };
    // Nothing of it shows before the account's settings are known, which say what of it can be
    // changed: it would be drawn twice.
    let known = create_memo(move || ours.get().is_some());
    let failed = create_memo(move || match roots.with(|roots| roots.read()) {
        Err(Pending::Failed(why)) => Some(why),
        Ok(_) | Err(Pending::Loading) => None,
    });
    let loading = move || {
        view! {
            <Show
                value={failed}
                fallback={|| view! {
                    <LoadingPane label="Loading settings…" />
                }}
            >|why: ReadSignal<String>|
                <FailedPane error={why.get_untracked()} />
            </Show>
        }
    };
    view! {
        <Show value={known} fallback={loading}>
            <Page>
                <Show value={move || ours.get() == Some(false)}>
                    <Text style=TextStyle::CAPTION>{NOT_OURS}</Text>
                </Show>
                <Section title="This device">
                    <List spacing=ROW_SPACING>
                        <Kinds
                            editor={editor}
                            layer={settings}
                            label="This device"
                            links={vec![Link::Display, Link::Input, Link::DefaultEditors, Link::Offline]}
                            blocked={blocked}
                            shown={shown}
                            summary={summary}
                        />
                        <Show value={move || push_device.with(Option::is_some)}>
                            <PushRow editor={editor} device={push_device} />
                        </Show>
                    </List>
                </Section>
                <Devices editor={editor} settings={settings} blocked={blocked} shown={shown} />
                <Workspaces editor={editor} shown={shown} />
                <Show value={own}>
                    <Section title="You">
                        <List spacing=ROW_SPACING>
                            <Yours editor={editor} shown={shown} />
                            <Show value={move || editor.organization_settings().is_some()}>
                                <Text style=TextStyle::CAPTION @test_id={"settings.only-yours"}>
                                    {ONLY_YOURS}
                                </Text>
                            </Show>
                        </List>
                    </Section>
                </Show>
                <Organization editor={editor} shown={shown} />
            </Page>
        </Show>
    }
}

/// A page the list opens beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Link {
    Display,
    Input,
    DefaultEditors,
    Offline,
    Devices,
    Profile(Uuid),
    /// The settings of a workspace.
    Workspace(Uuid),
    Storage,
    Tags,
    Policies,
}

impl Link {
    fn glyph(self) -> Glyph {
        match self {
            Link::Display => ICON_MONITOR,
            Link::Input => ICON_KEYBOARD,
            Link::DefaultEditors => ICON_LAYOUT_GRID,
            Link::Offline => ICON_CLOUD_OFF,
            Link::Devices => ICON_COLUMNS_3,
            Link::Profile(_) => ICON_MONITOR_SMARTPHONE,
            Link::Workspace(_) => ICON_FOLDER_COG,
            Link::Storage => ICON_HARD_DRIVE,
            Link::Tags => ICON_TAG,
            Link::Policies => ICON_BUILDING,
        }
    }

    fn test_id(self) -> String {
        match self {
            Link::Display => "settings.display".to_owned(),
            Link::Input => "settings.input".to_owned(),
            Link::DefaultEditors => "settings.default-editors".to_owned(),
            Link::Offline => "settings.offline".to_owned(),
            Link::Devices => "settings.devices".to_owned(),
            Link::Profile(profile) => format!("settings.profile.{profile}"),
            Link::Workspace(workspace) => format!("settings.workspace.{workspace}"),
            Link::Storage => "settings.storage".to_owned(),
            Link::Tags => "settings.personal-tags".to_owned(),
            Link::Policies => "settings.organization".to_owned(),
        }
    }
}

/// The links of one section. `shown` is the one whose page is shown, of any section's: each of
/// them lets go of what was clicked in it as another's page comes.
#[component]
fn Links(
    label: &'static str,
    links: Prop<Vec<Link>>,
    item: Func<Link, CollectionItem>,
    shown: Memo<Option<Link>>,
    on_open: Callback<Link>,
) -> NodeId {
    view! {
        <Collection
            label
            item
            current={shown}
            on_open={move |open: CollectionOpen<Link>| on_open.call(open.key)}
        >||
            <CollectionList
                keys={links}
                spacing=ROW_SPACING
                entry_test_id={Link::test_id}
                leading={|row: CollectionEntryHandle<Link>| {
                    Children::from([into_segment(view! {
                        <Text color=TextColor::Muted align=TextAlign::Center>
                            <Icon glyph={move || row.key.get().glyph()} />
                        </Text>
                    })])
                }}
            />
        </Collection>
    }
}

/// What is the account's own, whichever device it uses. Storage says no numbers: the page follows
/// the server's usage while it is open, and the list, open far more often, opens no stream for it.
#[component]
fn Yours(editor: Editor, shown: Memo<Option<Link>>) -> NodeId {
    let block = editor.block_id();
    let item = |link: Link| {
        let (label, description) = match link {
            Link::Tags => ("Your tags", "Only you see them"),
            _ => ("Storage", "What your blocks take on the server"),
        };
        CollectionItem {
            label: label.to_owned(),
            description: description.to_owned(),
            ..CollectionItem::default()
        }
    };
    view! {
        <Links
            label="You"
            links={vec![Link::Storage, Link::Tags]}
            item
            shown
            on_open={move |link: Link| match link {
                Link::Tags => {
                    if let Some(tags) = editor.personal_tags() {
                        editor.host().open_block(tags, TagsContent::CONTENT_TYPE);
                    }
                }
                _ => editor
                    .host()
                    .open_block_with(block, SettingsContent::CONTENT_TYPE, STORAGE_EDITOR),
            }}
        />
    }
}

const PUSH_DENIED: &str =
    "Notifications are blocked for this site. Allow them in the browser's site settings.";

/// Whether this device shows notifications while the app is closed
/// (projects/be3/guides/running/android.md, "Push notifications"), for hosts that can receive pushes; the
/// host asks for the person's permission when it is turned on, so this runs in their press.
#[component]
fn PushRow(editor: Editor, device: Memo<Option<PushDevice>>) -> NodeId {
    let on = create_memo(move || device.get() == Some(PushDevice::On));
    let denied = create_memo(move || device.get() == Some(PushDevice::Denied));
    let failed = create_signal(None::<String>);
    view! {
        <SettingsRow
            label="Notifications"
            description="Hear about new messages on this device while be-host is closed"
            note={move || match (denied.get(), failed.get()) {
                (true, _) => PUSH_DENIED.to_owned(),
                (false, Some(failure)) => failure,
                (false, None) => String::new(),
            }}
            locked={denied}
            compact=true
        >||
            <Switch
                on={Binding::new(on, move |on: bool| {
                    failed.set(None);
                    let asked = editor.host().set_push_device(on);
                    editor.then(asked, move |set| {
                        if let Err(failure) = set {
                            failed.set(Some(failure.to_string()));
                        }
                    });
                })}
                label="Notifications on this device"
                disabled={denied}
                @test_id={"settings.push-device"}
            />
        </SettingsRow>
    }
}

/// How many of the workspaces this device keeps offline, in words.
fn kept_offline(editor: Editor) -> Memo<String> {
    let workspaces = workspaces(editor);
    let resolved = editor.resolved_settings::<OfflineSettings>(editor.block_id());
    create_memo(move || {
        let personal = editor.organization_settings().is_none();
        let all = workspaces.get();
        let kept = resolved.with(|resolved| {
            all.iter()
                .filter(|workspace| OfflineSettings::choice(resolved, **workspace, personal).keep)
                .count()
        });
        match all.len() {
            0 => "No workspaces yet".to_owned(),
            1 if kept == 1 => "Your workspace is kept".to_owned(),
            1 => "Your workspace is not kept".to_owned(),
            count => format!("{kept} of {count} workspaces kept"),
        }
    })
}

pub(super) fn workspaces(editor: Editor) -> Memo<Vec<Uuid>> {
    let roots = editor.blocks().blocks(BlockQuery::Roots).signal();
    let account = editor.blocks().account_id();
    create_memo(move || {
        let mut found: Vec<Uuid> = roots
            .get()
            .into_iter()
            .flatten()
            .filter(|info| info.block_type == WORKSPACE_TYPE && info.access.can_view())
            .map(|info| info.id)
            .collect();
        found.sort_by_key(|id| {
            (
                editor
                    .blocks()
                    .info(*id)
                    .read()
                    .and_then(|info| info.author)
                    != Some(account),
                *id,
            )
        });
        found
    })
}

#[component]
fn Workspaces(editor: Editor, shown: Memo<Option<Link>>) -> DynamicSegment<ListItem> {
    let workspaces = workspaces(editor);
    let links = create_memo(move || {
        let workspaces = workspaces.get().into_iter();
        workspaces.map(Link::Workspace).collect::<Vec<_>>()
    });
    let item = move |link: Link| {
        let Link::Workspace(workspace) = link else {
            return CollectionItem::default();
        };
        let set = editor.settings_block(workspace).is_some();
        let manages = editor.blocks().access(workspace).read().can_manage();
        CollectionItem {
            label: block::name_of(editor, workspace),
            description: match (set, manages) {
                (true, _) => "Has settings of its own",
                (false, true) => "Nothing set yet",
                (false, false) => "Nothing set, and only its managers set them",
            }
            .to_owned(),
            disabled: !set && !manages,
            ..CollectionItem::default()
        }
    };
    view! {
        <Show value={move || !links.with(Vec::is_empty)}>
            <Section title="Workspaces">
                <Links
                    label="Workspaces"
                    links={links}
                    item
                    shown
                    on_open={move |link: Link| {
                        if let Link::Workspace(workspace) = link {
                            block::open_settings_of(editor, workspace);
                        }
                    }}
                />
            </Section>
        </Show>
    }
}

#[component]
fn Devices(
    editor: Editor,
    settings: ContentProjection<SettingsContent>,
    blocked: Memo<bool>,
    shown: Memo<Option<Link>>,
) -> NodeId {
    let block = editor.block_id();
    let profiles = settings.project(|settings| settings.root().profiles());
    let client = editor.host().client_id();
    let used = settings.project(move |settings| settings.root().profile(client));
    let children = editor.blocks().blocks(BlockQuery::Children(block)).signal();
    let links = create_memo(move || {
        let profiles = profiles.get().into_iter().map(Link::Profile);
        std::iter::once(Link::Devices)
            .chain(profiles)
            .collect::<Vec<_>>()
    });
    let item = move |link: Link| {
        let Link::Profile(profile) = link else {
            return CollectionItem {
                label: "Compare devices".to_owned(),
                description: "Where each device differs".to_owned(),
                ..CollectionItem::default()
            };
        };
        let kind = editor
            .content_of::<SettingsProfileContent>(profile)
            .read(|content| content.root().class)
            .ok()
            .flatten()
            .map(|class| class.name().to_owned());
        CollectionItem {
            label: children
                .get()
                .into_iter()
                .flatten()
                .find(|info| info.id == profile)
                .and_then(|info| info.name())
                .unwrap_or_else(|| "Profile".to_owned()),
            description: match (used.get() == Some(profile), kind) {
                (true, Some(kind)) => format!("This device · {kind}"),
                (true, None) => "This device".to_owned(),
                (false, kind) => kind.unwrap_or_default(),
            },
            ..CollectionItem::default()
        }
    };
    view! {
        <Section title="Devices">
            <List spacing=ROW_SPACING>
                <Links
                    label="Devices"
                    links={links}
                    item
                    shown
                    on_open={move |link: Link| match link {
                        Link::Profile(profile) => editor
                            .host()
                            .open_block(profile, SettingsProfileContent::CONTENT_TYPE),
                        _ => editor.host().open_block_with(
                            block,
                            SettingsContent::CONTENT_TYPE,
                            DEVICES_EDITOR,
                        ),
                    }}
                />
                <ActionRow
                    label="New settings profile"
                    glyph=ICON_PLUS
                    disabled={blocked}
                    @test_id={"settings.new-profile"}
                    on_click={move || {
                        let count = settings
                            .read(|settings| settings.root().profiles().len())
                            .unwrap_or(0);
                        let profile = editor.blocks().create_named(
                            &SettingsProfileContent::default(),
                            BlockParent::Block(editor.block_id()),
                            format!("Profile {}", count + 1),
                        );
                        settings.operate(Settings::list_profile(profile));
                        editor
                            .host()
                            .open_block(profile, SettingsProfileContent::CONTENT_TYPE);
                    }}
                />
            </List>
        </Section>
    }
}

#[component]
fn Organization(editor: Editor, shown: Memo<Option<Link>>) -> DynamicSegment<ListItem> {
    let settings = create_memo(move || editor.organization_settings());
    view! {
        <Show value={settings}>|settings: ReadSignal<Uuid>|
            <Section title="Organization">
                <Links
                    label="Organization"
                    links={vec![Link::Policies]}
                    item={move |_| CollectionItem {
                        label: "Policies".to_owned(),
                        description: match editor.blocks().access(settings.get()).read().can_manage() {
                            true => "You administer them",
                            false => "Set by its administrators",
                        }
                        .to_owned(),
                        ..CollectionItem::default()
                    }}
                    shown
                    on_open={move |_| {
                        editor.host().open_block_with(
                            settings.get_untracked(),
                            SettingsContent::CONTENT_TYPE,
                            ORGANIZATION_EDITOR,
                        );
                    }}
                />
            </Section>
        </Show>
    }
}

#[component]
pub fn SettingsProfileView(editor: Editor) -> NodeId {
    let profile = editor.block_content::<SettingsProfileContent>();
    let block = editor.block_id();
    let listed = editor.blocks().blocks(BlockQuery::Block(block));
    let _roots = store(editor.blocks().blocks(BlockQuery::Roots));
    let parent = create_memo(move || {
        listed
            .read()
            .ok()
            .and_then(|list| list.into_iter().next())
            .and_then(|info| info.parent?.block())
    });
    let ours = create_memo(move || is_own_settings(&editor, parent.get()?));
    let own = create_memo(move || ours.get() == Some(true));
    let setup = DeviceSetup::new(editor, profile, parent);
    let blocked = blocked(editor, profile, own);
    let client = editor.host().client_id();
    let used = create_memo(move || {
        parent.get().and_then(|parent| {
            editor
                .content_of::<SettingsContent>(parent)
                .read(|settings| settings.root().profile(client))
                .ok()
                .flatten()
        }) == Some(block)
    });
    let shown = kind_shown(editor, profile);
    let differs = setup.differs();
    let finished = create_signal(false);
    let setting_up =
        create_memo(move || used.get() && differs.get() && !blocked.get() && !finished.get());
    let browsing = move || {
        view! {
            <Section
                grouped=true
                title="Settings profile"
                description="What is set here replaces the settings for every device, on the devices that use this profile. What is not set follows them."
            >
                <SettingsRow
                    label={move || match used.get() {
                        true => "Used on this device".to_owned(),
                        false => "Not used on this device".to_owned(),
                    }}
                >||
                    <Show value={move || !used.get() && !blocked.get()}>
                        <Button
                            label="Use on this device"
                            role=ButtonRole::Primary
                            @test_id={"settings-profile.use"}
                            on_click={move || {
                                if let Some(settings) = parent.get_untracked() {
                                    editor
                                        .content_of::<SettingsContent>(settings)
                                        .operate(Settings::add_profile(client, block));
                                }
                            }}
                        />
                    </Show>
                </SettingsRow>
            </Section>
            <Section grouped=true title="In this profile">
                <Frame padding=CARD_PADDING>
                    <Kinds
                        editor={editor}
                        layer={profile}
                        label="In this profile"
                        links={vec![Link::Display, Link::Input, Link::DefaultEditors]}
                        blocked={blocked}
                        shown={shown}
                        summary={|_| None}
                    />
                </Frame>
            </Section>
        }
    };
    view! {
        <Page
            title={move || match setting_up.get() {
                true => SET_UP.to_owned(),
                false => String::new(),
            }}
            description={move || match setting_up.get() {
                true => SET_UP_CAPTION.to_owned(),
                false => String::new(),
            }}
        >
            <Show value={move || ours.get() == Some(false)}>
                <Text style=TextStyle::CAPTION>{NOT_OURS}</Text>
            </Show>
            <DeviceSection setup={setup} blocked={blocked} />
            <Show value={differs}>
                <DifferencesSection setup={setup} blocked={blocked} />
            </Show>
            <Show value={setting_up} fallback={browsing}>
                <SetUpDone on_done={move || finished.set(true)} />
            </Show>
        </Page>
    }
}

/// The links whose page is a block that a layer of settings holds, and the type of each block.
const KINDS: [(Link, Uuid); 5] = [
    (Link::Display, DisplaySettingsContent::CONTENT_TYPE),
    (Link::Input, InputSettingsContent::CONTENT_TYPE),
    (Link::DefaultEditors, EditorSettingsContent::CONTENT_TYPE),
    (Link::Offline, OfflineSettingsContent::CONTENT_TYPE),
    (Link::Tags, TagsContent::CONTENT_TYPE),
];

/// Which of `KINDS` has the page shown beside the list, of those `layer` holds.
fn kind_shown<C: Layer>(editor: Editor, layer: ContentProjection<C>) -> Memo<Option<Link>> {
    let focused = editor.focused().signal();
    let blocks = layer.project(|layer| KINDS.map(|(_, kind)| layer.kind(kind)));
    create_memo(move || {
        let shown = focused.with(|focused| focused.block_id)?;
        let at = blocks.with(|blocks| blocks.iter().position(|block| *block == Some(shown)))?;
        Some(KINDS[at].0)
    })
}

/// The link whose page is shown beside the list of `settings`: one, whichever section it is in.
fn page_shown(editor: Editor, settings: ContentProjection<SettingsContent>) -> Memo<Option<Link>> {
    let focused = editor.focused().signal();
    let kind = kind_shown(editor, settings);
    let profiles = settings.project(|settings| settings.root().profiles());
    let workspaces = workspaces(editor);
    create_memo(move || {
        let (shown, with) = focused.with(|focused| (focused.block_id, focused.editor));
        let shown = shown?;
        if shown == editor.block_id() {
            return match with? {
                DEVICES_EDITOR => Some(Link::Devices),
                STORAGE_EDITOR => Some(Link::Storage),
                _ => None,
            };
        }
        if profiles.with(|profiles| profiles.contains(&shown)) {
            return Some(Link::Profile(shown));
        }
        if editor.organization_settings() == Some(shown) {
            return Some(Link::Policies);
        }
        kind.get().or_else(|| {
            let workspaces = workspaces.get();
            workspaces
                .into_iter()
                .find(|workspace| editor.settings_block(*workspace) == Some(shown))
                .map(Link::Workspace)
        })
    })
}

fn blocked<C: Layer>(editor: Editor, layer: ContentProjection<C>, own: Memo<bool>) -> Memo<bool> {
    let loaded = layer.project(|_| true);
    let read_only = editor.read_only();
    create_memo(move || !loaded.get() || read_only.get() || !own.get())
}

/// The kinds of settings `layer` holds a block for, each made when it is first opened. `summary` says
/// more of one than what is in it.
#[component]
fn Kinds<C: Layer>(
    editor: Editor,
    layer: ContentProjection<C>,
    label: &'static str,
    links: Vec<Link>,
    blocked: Memo<bool>,
    shown: Memo<Option<Link>>,
    summary: Func<Link, Option<String>>,
) -> NodeId {
    let item = move |link: Link| {
        let (label, description) = match link {
            Link::Input => ("Input", "Keyboard, pointers and pasting"),
            Link::DefaultEditors => ("Default editors", "Which editor opens each type"),
            Link::Offline => ("Offline", "Workspaces kept on this device"),
            _ => ("Display", "Theme, scale, screens, sleep and lock"),
        };
        CollectionItem {
            label: label.to_owned(),
            description: summary.call(link).unwrap_or_else(|| description.to_owned()),
            disabled: blocked.get(),
            ..CollectionItem::default()
        }
    };
    // Asked for ahead of a click: one that is gone is made anew.
    let gone = create_memo(move || {
        let held = layer.read(|layer| KINDS.map(|(_, kind)| layer.kind(kind)));
        let held = held.unwrap_or_default().into_iter().flatten();
        held.filter(|block| editor.gone(*block)).collect::<Vec<_>>()
    });
    view! {
        <Links
            label
            links
            item
            shown
            on_open={move |link: Link| match link {
                Link::Display => open::<C, DisplaySettingsContent>(editor, layer, gone),
                Link::Input => open::<C, InputSettingsContent>(editor, layer, gone),
                Link::DefaultEditors => open::<C, EditorSettingsContent>(editor, layer, gone),
                Link::Offline => open::<C, OfflineSettingsContent>(editor, layer, gone),
                _ => {}
            }}
        />
    }
}

fn open<C: Layer, K: BlockContent + Default>(
    editor: Editor,
    layer: ContentProjection<C>,
    gone: Memo<Vec<Uuid>>,
) {
    let held = layer.read(|layer| layer.kind(K::CONTENT_TYPE));
    let there = |block: &Uuid| gone.with_untracked(|gone| !gone.contains(block));
    let held = held.ok().flatten();
    let id = held.filter(there).unwrap_or_else(|| {
        if held.is_some() {
            editor.host().report_failure(SETTINGS_LOST);
        }
        let block = editor.create_child(&K::default());
        layer.operate(C::set_kind(K::CONTENT_TYPE, block));
        block
    });
    editor.host().open_block(id, K::CONTENT_TYPE);
}

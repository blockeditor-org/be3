use std::cell::RefCell;

use be_sdk_beui::be_sdk_ui::{BlockCatalog, BlockTypes};
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::dock::{DockJoin, TabId, dock_menu};
use be_sdk_beui::beui::icons::{ICON_CLOUD_OFF, ICON_LOCK};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{
    AccessLevel, BlockInfo, BlockList, BlockParent, BlockQuery, LiveExt, Unreadable,
};
use be_sdk_beui::{
    ArtifactState, ChildBlock, ChildBlockHandle, ChildDockTab, ChildMode, ChildTarget, Editor,
    TopBar,
};
use uuid::Uuid;

use super::artifact::ArtifactBar;
use super::block_menu::with_block_menu;
use super::deleted::DeletedBar;
use super::linked::LinkedBar;
use super::lost::SaidLost;
use super::tab::TabItem;
use super::unreadable::UnreadableBar;
use super::workspace::{PanelStatus, Workspace};
use beui::Align;

const PANEL_PADDING: Space = Space::Lg;
const PANEL_SPACING: Space = Space::Sm;

#[derive(Clone, PartialEq)]
pub struct Refs {
    pub state: Ready<()>,
    pub list: Vec<BlockInfo>,
}

impl Default for Refs {
    fn default() -> Self {
        Self {
            state: Err(Pending::Loading),
            list: Vec::new(),
        }
    }
}

impl Refs {
    fn sort(&mut self, types: &BlockCatalog) {
        self.list.sort_by_cached_key(|info| {
            (info.deleted, info.label(types).name.to_lowercase(), info.id)
        });
    }
}

#[derive(Clone, PartialEq)]
pub struct TabInfo {
    pub item: TabItem,
    pub editor: Option<Uuid>,
    pub view: Option<Uuid>,
    pub access: AccessLevel,
    pub ceiling: AccessLevel,
    pub can_edit: bool,
    pub dynamic_artifact: bool,
    pub type_name: String,
    pub parent: Option<BlockParent>,
    pub container: Option<Uuid>,
    pub parents: Refs,
    pub references: Refs,
    pub backrefs: Refs,
    pub artifact: Option<ArtifactState>,
    pub deleted: Option<Deleted>,
    /// It is shown in an editor of something else, which says what it can about the block (a folder
    /// in the files): the block's own content is not what is shown.
    pub about: bool,
    /// The host is offline and holds no version of the block's content, so it cannot open it.
    pub out_of_reach: bool,
    /// What the block holds that cannot be read here (`BlockInfo::unreadable`).
    pub unreadable: Option<Unreadable>,
}

#[derive(Clone, PartialEq)]
pub struct Deleted {
    pub root: Uuid,
    pub inside: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Content {
    Block,
    Denied,
    OutOfReach,
}

#[derive(Default)]
pub struct Watched {
    id: Option<Uuid>,
    parents: Option<BlockList>,
    references: Option<BlockList>,
    backrefs: Option<BlockList>,
}

impl Watched {
    fn follow(&mut self, editor: Editor, id: Uuid) {
        if self.id == Some(id) {
            return;
        }
        self.id = Some(id);
        self.parents = Some(editor.blocks(BlockQuery::Parents(id)));
        self.references = Some(editor.blocks(BlockQuery::References(id)));
        self.backrefs = Some(editor.blocks(BlockQuery::Backrefs(id)));
    }
}

fn refs(list: Option<&BlockList>) -> Refs {
    list.map_or_else(Refs::default, |list| match list.get() {
        Ok(list) => Refs {
            state: Ok(()),
            list,
        },
        Err(pending) => Refs {
            state: Err(pending),
            list: Vec::new(),
        },
    })
}

pub fn read_info(workspace: &Workspace, tab: TabId, watched: &RefCell<Watched>) -> Option<TabInfo> {
    let item = workspace.tab(tab)?;
    read_item_info(workspace, item, workspace.view_of(tab), watched)
}

fn read_owner_info(
    workspace: &Workspace,
    block: Uuid,
    watched: &RefCell<Watched>,
) -> Option<TabInfo> {
    let block_type = workspace.known_type(block)?;
    read_item_info(workspace, TabItem::new(block, block_type), None, watched)
}

fn read_item_info(
    workspace: &Workspace,
    item: TabItem,
    view: Option<Uuid>,
    watched: &RefCell<Watched>,
) -> Option<TabInfo> {
    workspace.record_type(item.id, item.block_type);
    let mut watched = watched.borrow_mut();
    watched.follow(workspace.editor(), item.id);
    let access = workspace.access(item.id);
    let ceiling = workspace.ceiling(item.id);
    let own = workspace.info(item.id);
    let dynamic_artifact = own.as_ref().is_some_and(BlockInfo::is_artifact);
    let out_of_reach = own.as_ref().is_some_and(|info| info.out_of_reach);
    let unreadable = own.as_ref().and_then(|info| info.unreadable);
    let parent = own.as_ref().and_then(|info| info.parent);
    let parents = refs(watched.parents.as_ref());
    let mut references = refs(watched.references.as_ref());
    let mut backrefs = refs(watched.backrefs.as_ref());
    for reference in parents
        .list
        .iter()
        .chain(references.list.iter())
        .chain(backrefs.list.iter())
    {
        workspace.record_reference_types(reference);
    }
    let types = workspace.types();
    references.sort(&types);
    backrefs.sort(&types);
    let deleted = own.filter(|info| info.deleted).map(|info| {
        let root = parents.list.iter().find(|above| above.deleted);
        Deleted {
            root: root.map_or(info.id, |root| root.id),
            inside: root.map(|root| root.label(types.as_ref()).name),
        }
    });
    let type_name = types
        .display_name(item.block_type)
        .map_or_else(|| item.block_type.to_string(), str::to_owned);
    let about = item.page
        && (item.editor).is_some_and(|editor| !types.edits(editor, item.block_type, None));
    Some(TabInfo {
        editor: workspace.editor_of(&item),
        item,
        view,
        access,
        ceiling,
        can_edit: workspace.can_edit(item.id),
        dynamic_artifact,
        type_name,
        parent,
        container: workspace.container_of(item.id),
        parents,
        references,
        backrefs,
        artifact: dynamic_artifact
            .then(|| workspace.editor().artifact(item.id).get())
            .flatten(),
        deleted,
        about,
        out_of_reach,
        unreadable,
    })
}

#[component]
pub(crate) fn BlockPanel(
    workspace: Workspace,
    tab: TabId,
    bar: BuildFn<NodeId>,
    preview: Prop<Option<ChildTarget>>,
    on_details: Callback<()>,
    on_history: Option<Callback<()>>,
) -> NodeId {
    let info = create_signal(None::<TabInfo>);
    let watched = RefCell::new(Watched::default());
    create_effect(move || {
        info.set(read_info(&workspace, tab, &watched));
    });
    let editor = workspace.editor();
    let phone = workspace.phone;
    // On a phone the stacked dock's bar stands in for the frame's own (`Editor::on_phone`).
    let top_bar = create_memo(move || match phone.get() {
        true => TopBar::Hidden,
        false => TopBar::Shown,
    });
    let session = untrack(|| workspace.tab(tab)).is_some_and(|item| {
        item.block_type
            == <be_sdk_beui::be_block_content::EditorViewContent as be_sdk_beui::be_block_content::BlockContent>::CONTENT_TYPE
    });
    let previewing = create_memo(move || preview.with(Option::is_some));
    let child_menu = create_signal(Vec::<MenuNode>::new());
    dock_menu(create_memo(move || {
        let nodes = child_menu.get();
        match session {
            true => nodes,
            false => info.with(|info| match info {
                Some(info) => with_block_menu(workspace, info, on_history, nodes),
                None => nodes,
            }),
        }
    }));
    let docked_tab = RenderFn::new(move |docked: ChildDockTab| {
        view! {
            <DockedBlockTab
                workspace={workspace}
                info={info.read_only()}
                session
                docked
                on_history
                bar={move || bar.call()}
            />
        }
    });
    view! {
        <SaidLost workspace={workspace} of={vec![info.read_only()]} shown={!session}>
            <List spacing=Space::None>
                {(!session).then(|| view! {
                    <ArtifactBar workspace={workspace} info={info.read_only()} />
                    <DeletedBar workspace={workspace} info={info.read_only()} />
                    <UnreadableBar workspace={workspace} info={info.read_only()} />
                    <LinkedBar workspace={workspace} info={info.read_only()} />
                })}
                <TabBar bar={move || bar.call()} own=true />
                <KeepAlive>
                    <Show value={move || !previewing.get()}>
                        <ListItem grow=1.0>
                            <Kept>
                                <Dynamic
                                    value={move || match info.get() {
                                        // A Join member's editor opens with no content.
                                        Some(info) if !info.access.can_join() => Content::Denied,
                                        Some(info) if info.out_of_reach && !info.about => Content::OutOfReach,
                                        Some(_) | None => Content::Block,
                                    }}
                                >|content: Content| {
                                    match content {
                                        Content::Denied => view! {
                                            <AccessDenied info={info.read_only()} />
                                        },
                                        Content::OutOfReach => view! {
                                            <OutOfReach />
                                        },
                                        Content::Block => view! {
                                            <BlockChild
                                                workspace
                                                tab
                                                info={info.read_only()}
                                                menu={child_menu}
                                                docked_tab
                                                top_bar={top_bar}
                                                on_details={on_details}
                                            />
                                        },
                                    }
                                }</Dynamic>
                            </Kept>
                        </ListItem>
                    </Show>
                </KeepAlive>
                <Show value={previewing}>
                    <ListItem grow=1.0>
                        <RevisionPreview editor preview />
                    </ListItem>
                </Show>
            </List>
        </SaidLost>
    }
}

/// A revision's preview, inside the tab's body under the revision bar: its editor's dock does not
/// join the tab, which would take the whole tab and hide that bar.
#[component]
fn RevisionPreview(editor: Editor, preview: Prop<Option<ChildTarget>>) -> NodeId {
    provide_context(DockJoin::none());
    view! {
        <ChildBlock
            editor
            block={preview}
            mode=ChildMode::Live
            own_frame=true
            top_bar=TopBar::Hidden
            @test_id={"workspace.revision.preview"}
        >|handle: ChildBlockHandle|
            <PanelStatus editor state={handle.state} loading="Loading the revision" />
        </ChildBlock>
    }
}

#[component]
fn BlockChild(
    workspace: Workspace,
    tab: TabId,
    info: ReadSignal<Option<TabInfo>>,
    menu: Signal<Vec<MenuNode>>,
    docked_tab: RenderFn<ChildDockTab, NodeId>,
    top_bar: Memo<TopBar>,
    on_details: be_sdk_beui::beui::reactive::Callback<()>,
) -> NodeId {
    let editor = workspace.editor();
    let target = create_memo(move || {
        info.with(|info| {
            info.as_ref().map(|info| {
                let target =
                    ChildTarget::new(info.item.id, info.item.block_type).edited_with(info.editor);
                match info.view {
                    Some(view) => target.viewed_by(view),
                    None => target,
                }
            })
        })
    });
    view! {
        <ChildBlock
            editor={editor}
            block={target}
            mode=ChildMode::Live
            own_frame=true
            top_bar={top_bar}
            on_details={on_details}
            docked_tab={docked_tab}
            @test_id={"workspace.block"}
        >|handle: ChildBlockHandle| {
            workspace.follow_child(tab, handle.state);
            let own = handle.menu;
            create_effect(move || menu.set(own.get()));
            on_cleanup(move || menu.set(Vec::new()));
            view! {
                <PanelStatus editor state={handle.state} loading="Loading the block" />
            }
        }</ChildBlock>
    }
}

#[component]
fn DockedBlockTab(
    workspace: Workspace,
    info: ReadSignal<Option<TabInfo>>,
    session: bool,
    docked: ChildDockTab,
    on_history: Option<Callback<()>>,
    bar: BuildFn<NodeId>,
) -> NodeId {
    let ChildDockTab {
        menu,
        body,
        owner,
        aside,
    } = docked;
    let own = owner.is_none();
    let (outer, in_session) = (info, session);
    let on_history = on_history.filter(|_| own);
    let (info, session) = match owner {
        None => (info, session),
        Some(block) => {
            let owned = create_signal(None::<TabInfo>);
            let watched = RefCell::new(Watched::default());
            create_effect(move || owned.set(read_owner_info(&workspace, block, &watched)));
            let session = untrack(|| workspace.known_type(block)) == Some(
                <be_sdk_beui::be_block_content::EditorViewContent as be_sdk_beui::be_block_content::BlockContent>::CONTENT_TYPE,
            );
            (owned.read_only(), session)
        }
    };
    dock_menu(create_memo(move || {
        let nodes = menu.get();
        match session {
            true => nodes,
            false => info.with(|info| match info {
                Some(info) => with_block_menu(workspace, info, on_history, nodes),
                None => nodes,
            }),
        }
    }));
    // A document with a dock of its own says it once, over its page, for all it holds, and one that
    // is kept for what is shown as its page.
    let lost = match in_session {
        true => vec![info],
        false => vec![outer, info],
    };
    view! {
        <SaidLost workspace={workspace} of={lost} shown={!session && !aside}>
            <List spacing=Space::None>
                {(!session).then(|| view! {
                    <ArtifactBar workspace={workspace} info={info} />
                    <DeletedBar workspace={workspace} info={info} />
                    <UnreadableBar workspace={workspace} info={info} />
                    <LinkedBar workspace={workspace} info={info} />
                })}
                <TabBar bar={move || bar.call()} own />
                <ListItem grow=1.0>
                    <Layers @test_id={"workspace.block"}>{body}</Layers>
                </ListItem>
            </List>
        </SaidLost>
    }
}

#[component]
fn TabBar(bar: BuildFn<NodeId>, own: bool) -> NodeId {
    match own {
        true => bar.call(),
        false => view! {
            <List spacing=Space::None />
        },
    }
}

/// A tab whose block this device has never read, opened offline: it opens once the host
/// reconnects, when `out_of_reach` clears.
#[component]
fn OutOfReach() -> NodeId {
    view! {
        <Frame padding=PANEL_PADDING @test_id={"workspace.out-of-reach"}>
            <List spacing=PANEL_SPACING align=Align::Center>
                <Text style=TextStyle::HEADING>
                    <Icon glyph=ICON_CLOUD_OFF />
                    "Not on this device yet"
                </Text>
                <Text style=TextStyle::CAPTION>
                    "This block hasn't been opened on this device, so it can't open while you're offline."
                </Text>
                <Text style=TextStyle::CAPTION>"It opens once you're back online."</Text>
            </List>
        </Frame>
    }
}

#[component]
fn AccessDenied(info: ReadSignal<Option<TabInfo>>) -> NodeId {
    let simulated = create_memo(move || {
        info.with(|info| info.as_ref().is_some_and(|info| info.ceiling.can_view()))
    });
    let first = create_memo(move || match simulated.get() {
        true => "An account that only knows this block exists cannot open it.".to_owned(),
        false => "You do not have permission to open this block.".to_owned(),
    });
    let second = create_memo(move || match simulated.get() {
        true => "Switch back to Can view or Can edit to see it.".to_owned(),
        false => "Ask someone who can edit it to share it with you.".to_owned(),
    });
    view! {
        <Frame padding=PANEL_PADDING>
            <List spacing=PANEL_SPACING align=Align::Center>
                <Text style=TextStyle::HEADING>
                    <Icon glyph=ICON_LOCK />
                    "No access"
                </Text>
                <Text style=TextStyle::CAPTION>{first}</Text>
                <Text style=TextStyle::CAPTION>{second}</Text>
            </List>
        </Frame>
    }
}

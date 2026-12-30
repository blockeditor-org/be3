use be_sdk_beui::Unreadable;
use be_sdk_beui::beui::dock::{DockTabControl, use_dock_tab};
use be_sdk_beui::beui::icons::ICON_TRIANGLE_ALERT;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{AboveEmbeds, NodeId, Vec2};
use uuid::Uuid;

use super::artifact::ArtifactBar;
use super::deleted::DeletedBar;
use super::linked::LinkedBar;
use super::panel::TabInfo;
use super::unreadable::UnreadableBar;
use super::workspace::Workspace;

/// A document that something is said of, and what of it: nothing while `info` is none. It is named
/// where another is spoken of beside it.
#[derive(Clone, Copy)]
pub(crate) struct Subject {
    pub info: Memo<Option<TabInfo>>,
    name: Memo<Option<String>>,
}

impl Subject {
    /// `title` with the document's name, where it is named.
    pub(crate) fn titled(self, title: impl Into<String>) -> Memo<String> {
        let title = title.into();
        create_memo(move || match self.name.get() {
            Some(name) => format!("{title} “{name}”"),
            None => title.clone(),
        })
    }
}

/// The tabs of a joined dock and the documents each may speak for. What there is to say of a
/// document is said in one of them: a page of it that is shown, or a panel that stands aside while
/// none is.
#[derive(Clone, Copy)]
pub(crate) struct Speakers(Signal<Vec<Speaker>>);

struct Speaker {
    tab: DockTabControl,
    aside: bool,
    of: Vec<Option<Uuid>>,
}

impl Speakers {
    pub(crate) fn new() -> Self {
        Self(create_signal(Vec::new()))
    }

    /// Whether the tab the caller is built in, which may speak for the documents `of` (none is the
    /// one whose dock it is), does for each.
    pub(crate) fn join(
        self,
        aside: bool,
        of: Vec<Option<Uuid>>,
    ) -> impl Fn(Option<Uuid>) -> bool + Copy {
        let tab = use_dock_tab();
        if let Some(tab) = tab {
            let speaker = Speaker { tab, aside, of };
            self.0.update(|speakers| speakers.push(speaker));
            on_cleanup(move || {
                if self.0.is_alive() {
                    self.0
                        .update(|speakers| speakers.retain(|held| held.tab.tab() != tab.tab()));
                }
            });
        }
        let own = tab.map(|tab| tab.tab());
        move |document| {
            // The dock may hold a tab's body a while longer than the panel it is of.
            if !self.0.is_alive() {
                return false;
            }
            self.0.with(|speakers| {
                let shown = speakers
                    .iter()
                    .filter(|held| held.of.contains(&document) && held.tab.shown());
                let speaks = shown.min_by_key(|held| held.aside);
                speaks.is_none_or(|held| Some(held.tab.tab()) == own)
            })
        }
    }
}

/// The page `children` of the document `page`, and over its top what there is to say of that for as
/// long as it is open: that an update loses it (`BlockCatalog::early`), that it was deleted, can't
/// be read, is made from another or is linked elsewhere. A kept document may hold another as its
/// page, which is then `within` it, and what there is to say of both is said. The page runs on
/// beneath what is said, whose height it is given as insets, as it is a phone's bar. Nothing is
/// said over one shown full screen.
#[component]
pub(crate) fn Said(
    workspace: Workspace,
    page: Memo<Option<TabInfo>>,
    #[prop(default = None)] within: Option<Memo<Option<TabInfo>>>,
    children: Child,
) -> NodeId {
    // Apart, as the dock changes a moment after a closing tab's `info` is gone.
    let tab = use_dock_tab();
    let covers = create_memo(move || !tab.is_some_and(|tab| tab.fullscreen()));
    let within = create_memo(move || within.filter(|_| covers.get())?.get());
    let page = create_memo(move || {
        let mut page = page.get().filter(|_| covers.get())?;
        let root = |info: &TabInfo| info.deleted.as_ref().map(|deleted| deleted.root);
        // Restored with the one it is within.
        if within.with(|within| within.as_ref().and_then(root)) == root(&page) {
            page.deleted = None;
        }
        Some(page)
    });
    let two = create_memo(move || page.with(Option::is_some) && within.with(Option::is_some));
    let named = move |info: Memo<Option<TabInfo>>| Subject {
        info,
        name: create_memo(move || {
            let item = info
                .with(|info| Some(info.as_ref()?.item))
                .filter(|_| two.get())?;
            Some(workspace.label(item.id, item.block_type).name)
        }),
    };
    let (within, page) = (named(within), named(page));
    let lost = create_memo(move || {
        let lost = |said: Subject| {
            let kind = said.info.with(|info| lost_as(workspace, info.as_ref()?))?;
            Some((kind, said.name.get()))
        };
        lost(within).or_else(|| lost(page))
    });
    let line = NodeRef::new();
    let size = create_signal(Vec2::ZERO);
    // Read before the page, and drawn over it.
    let built = view! {
        <Layers>
            // It ends the insets it is offered: a banner's fill would run on beneath a phone's
            // floating bar.
            <Frame raised=true>
                <List spacing=Space::None>
                    <Frame @node_ref=&line fill=ColorRole::Background>
                        <List spacing=Space::None>
                            <LostBar lost />
                            <ArtifactBar workspace said={within} />
                            <DeletedBar workspace said={within} />
                            <UnreadableBar workspace said={within} />
                            <LinkedBar workspace said={within} />
                            <ArtifactBar workspace said={page} />
                            <DeletedBar workspace said={page} />
                            <UnreadableBar workspace said={page} />
                            <LinkedBar workspace said={page} />
                        </List>
                    </Frame>
                </List>
            </Frame>
            <Frame padding={move || Padding::ZERO.top(Space::Custom(size.get().y))}>
                {children}
            </Frame>
        </Layers>
    };
    let line = line.get();
    report_size(line, size);
    above_embeds(line, Some(AboveEmbeds::Paints));
    built
}

/// What an update loses the document as, if it does. A list of what is in it, in the editor of
/// something else, says nothing, nor does one that can't be read.
fn lost_as(workspace: Workspace, info: &TabInfo) -> Option<String> {
    let read = info.access.can_join()
        && !info.about
        && !matches!(
            info.unreadable,
            Some(Unreadable::Damaged | Unreadable::Gone)
        );
    let early = read && workspace.types().early(info.item.block_type);
    early.then(|| in_a_sentence(&info.type_name))
}

#[component]
fn LostBar(lost: Memo<Option<(String, Option<String>)>>) -> DynamicSegment<ListItem> {
    view! {
        <Show value={lost}>|lost: ReadSignal<(String, Option<String>)>|
            <Banner
                @test_id={"workspace.lost"}
                glyph=ICON_TRIANGLE_ALERT
                title={move || {
                    let what = lost.with(|(kind, name)| match name {
                        Some(name) => format!("The {kind} “{name}”"),
                        None => format!("This {kind}"),
                    });
                    format!(
                        "{what} will be lost when the app updates. Don't keep anything important in it."
                    )
                }}
                warning=true
            />
        </Show>
    }
}

/// The name of a kind as it is written within a sentence: "canvas", but "PDF" and "3D scene".
fn in_a_sentence(name: &str) -> String {
    let word = |word: &str| match word.chars().skip(1).any(char::is_uppercase) {
        true => word.to_owned(),
        false => word.to_lowercase(),
    };
    name.split(' ').map(word).collect::<Vec<_>>().join(" ")
}

use be_sdk_beui::Unreadable;
use be_sdk_beui::beui::dock::use_dock_tab;
use be_sdk_beui::beui::icons::ICON_TRIANGLE_ALERT;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{AboveEmbeds, NodeId, Vec2};

use super::artifact::ArtifactBar;
use super::deleted::DeletedBar;
use super::linked::LinkedBar;
use super::panel::TabInfo;
use super::unreadable::UnreadableBar;
use super::workspace::Workspace;

/// The page `children` of a document, and over its top what there is to say of it for as long as it
/// is open: that an update loses it (`BlockCatalog::early`), that it was deleted, can't be read, is
/// made from another or is linked elsewhere. It may be the page of two, `of`, as a kept document may
/// hold another as its page: that an update loses them is then said of the first alone. The page runs on beneath what is said, whose height it is given as insets, as it is
/// a phone's bar. Nothing is said over one shown full screen.
#[component]
pub(crate) fn Said(
    workspace: Workspace,
    of: Vec<ReadSignal<Option<TabInfo>>>,
    children: Child,
) -> NodeId {
    // Apart, as the dock changes a moment after a closing tab's `info` is gone.
    let tab = use_dock_tab();
    let covers = create_memo(move || !tab.is_some_and(|tab| tab.fullscreen()));
    let of = store(of);
    let lost = create_memo(move || {
        let kind = |info: &ReadSignal<Option<TabInfo>>| {
            info.with(|info| lost_as(workspace, info.as_ref()?))
        };
        of.with(|of| of.iter().find_map(kind))
    });
    let line = NodeRef::new();
    let size = create_signal(Vec2::ZERO);
    let built = view! {
        <Layers>
            <Frame padding={move || Padding::ZERO.top(Space::Custom(size.get().y))}>
                {children}
            </Frame>
            <List spacing=Space::None>
                // It ends the insets it is offered: a banner's fill would run on beneath a phone's
                // floating bar.
                <Frame @node_ref=&line fill=ColorRole::Background>
                    <Layers>
                        <Show value={covers}>
                            <List spacing=Space::None>
                                <LostBar kind={lost} />
                                <ForEach
                                    value={(0..of.with(Vec::len)).collect::<Vec<_>>()}
                                >|at: usize| {
                                    let info = of.with(|of| of[at]);
                                    view! {
                                        <List spacing=Space::None>
                                            <ArtifactBar workspace info />
                                            <DeletedBar workspace info />
                                            <UnreadableBar workspace info />
                                            <LinkedBar workspace info />
                                        </List>
                                    }
                                }</ForEach>
                            </List>
                        </Show>
                    </Layers>
                </Frame>
            </List>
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
fn LostBar(kind: Memo<Option<String>>) -> DynamicSegment<ListItem> {
    view! {
        <Show value={kind}>|kind: ReadSignal<String>|
            <Banner
                @test_id={"workspace.lost"}
                glyph=ICON_TRIANGLE_ALERT
                title={move || format!(
                    "This {} will be lost when the app updates. Don't keep anything important in it.",
                    kind.get()
                )}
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

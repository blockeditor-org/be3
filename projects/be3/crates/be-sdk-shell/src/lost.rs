use be_sdk_beui::Unreadable;
use be_sdk_beui::beui::dock::use_dock_tab;
use be_sdk_beui::beui::icons::ICON_TRIANGLE_ALERT;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{AboveEmbeds, NodeId, Vec2};

use super::panel::TabInfo;
use super::workspace::Workspace;

/// The page `children` of a document, and over its top, for as long as it is open, that an update
/// loses it (`BlockCatalog::early`): the document, or the first of those named, `of`, that it does,
/// as a kept one may hold another as its page. A list of what is in it, in the editor of something
/// else, says nothing, nor does one that can't be read. The page runs on beneath the
/// line, whose height it is given as insets, as it is a phone's bar. Nothing is said over one shown
/// full screen, or that is not `shown` as the page of its document.
#[component]
pub(crate) fn SaidLost(
    workspace: Workspace,
    of: Vec<ReadSignal<Option<TabInfo>>>,
    shown: bool,
    children: Child,
) -> NodeId {
    let lost = create_memo(move || {
        of.iter().find_map(|info| {
            info.with(|info| {
                let info = info.as_ref()?;
                let read = info.access.can_join()
                    && !info.about
                    && !matches!(
                        info.unreadable,
                        Some(Unreadable::Damaged | Unreadable::Gone)
                    );
                let early = read && workspace.types().early(info.item.block_type);
                early.then(|| in_a_sentence(&info.type_name))
            })
        })
    });
    // Apart, as the dock changes a moment after a closing tab's `info` is gone.
    let tab = use_dock_tab();
    let covers = create_memo(move || shown && !tab.is_some_and(|tab| tab.fullscreen()));
    let kind = create_memo(move || lost.get().filter(|_| covers.get()));
    let line = NodeRef::new();
    let size = create_signal(Vec2::ZERO);
    let built = view! {
        <Layers>
            <Frame padding={move || Padding::ZERO.top(Space::Custom(size.get().y))}>
                {children}
            </Frame>
            <List spacing=Space::None>
                <List @node_ref=&line spacing=Space::None>
                    <Show value={kind}>|kind: ReadSignal<String>|
                        // It ends the insets the line is offered, whose fill would run on
                        // beneath a phone's floating bar as a banner's does.
                        <Frame fill=ColorRole::Background>
                            <Banner
                                @test_id={"workspace.lost"}
                                glyph=ICON_TRIANGLE_ALERT
                                title={move || format!(
                                    "This {} will be lost when the app updates. Don't keep anything important in it.",
                                    kind.get()
                                )}
                                warning=true
                            />
                        </Frame>
                    </Show>
                </List>
            </List>
        </Layers>
    };
    let line = line.get();
    report_size(line, size);
    above_embeds(line, Some(AboveEmbeds::Paints));
    built
}

/// The name of a kind as it is written within a sentence: "canvas", but "PDF" and "3D scene".
fn in_a_sentence(name: &str) -> String {
    let word = |word: &str| match word.chars().skip(1).any(char::is_uppercase) {
        true => word.to_owned(),
        false => word.to_lowercase(),
    };
    name.split(' ').map(word).collect::<Vec<_>>().join(" ")
}

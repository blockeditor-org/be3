use be_sdk_beui::beui::icons::ICON_TRIANGLE_ALERT;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;

use super::panel::TabInfo;
use super::workspace::Workspace;

/// Says of a document whose type may still change (`BlockCatalog::early`) that an update loses it,
/// for as long as it is open.
#[component]
pub(crate) fn LostBar(
    workspace: Workspace,
    info: ReadSignal<Option<TabInfo>>,
) -> DynamicSegment<ListItem> {
    let kind = create_memo(move || {
        info.with(|info| {
            let info = info.as_ref().filter(|info| info.access.can_view())?;
            let early = workspace.types().early(info.item.block_type);
            early.then(|| in_a_sentence(&info.type_name))
        })
    });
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

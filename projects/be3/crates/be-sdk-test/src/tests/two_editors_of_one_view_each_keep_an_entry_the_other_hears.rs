use be_sdk_beui::EditorExt;
use be_sdk_beui::be_block_content::{EditorView, ViewStateKind};
use be_sdk_beui::testing::{Host, open};
use be_wasm_schema::Schema;

use super::*;

/// Where a page of a tab stands, kept of the block it shows.
#[derive(Clone, Copy, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Stands(u32);

impl ViewStateKind for Stands {
    const ID: Uuid = Uuid::from_u128(1);
}

const VIEW: Uuid = Uuid::from_u128(0xf);

struct PageRoot;

#[component]
impl BeuiRoot for PageRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        // Read as it changes, as a page does.
        let kept = create_memo(move || {
            let each = editor.view_state::<Stands>().each();
            each.map_or(String::new(), |each| format!("{} kept", each.len()))
        });
        view! {
            <Root>
                <Text>{kept}</Text>
            </Root>
        }
    }
}

type Page = BeuiTest<PageRoot>;

fn stands(page: &Page, block: Uuid) -> Option<u32> {
    let kept = page.editor().view_state::<Stands>().of(block);
    let kept = kept.get_untracked().expect("the view is read");
    let each = untrack(|| page.editor().view_state().each());
    let each = each.expect("the view is read").into_iter();
    let each = each.filter(|(of, _)| *of == block).map(|(_, kept)| kept);
    assert_eq!(each.last(), kept);
    kept.map(|stands| stands.0)
}

/// Lets both send what they keep and hear of the other's.
fn settle(pages: &mut [&mut Page]) {
    for page in pages.iter_mut() {
        page.kept_view(Some(VIEW));
    }
    for page in pages {
        page.run();
    }
}

/// Two pages of a tab, whose view they share.
#[test]
fn two_editors_of_one_view_each_keep_an_entry_the_other_hears() {
    let [first, second] = [1, 2].map(Uuid::from_u128);
    let [one, two] = [first, second].map(|block| {
        let host = Host::default();
        host.set_view_block(Some(VIEW));
        open(&host, block)
    });
    let mut one: Page = BeuiTest::new(one);
    one.hold(Some(VIEW), EditorView::document(Some(first)));
    let mut two: Page = BeuiTest::new_beside(&one, two);
    one.run();
    two.run();

    let keep = |page: &Page, block, to| {
        let view = page.editor().view_state().of(block);
        view.set(Some(Stands(to)));
    };
    keep(&one, first, 5);
    settle(&mut [&mut one, &mut two]);
    assert_eq!(stands(&two, first), Some(5), "the other hears it");
    assert_eq!(stands(&two, second), None);

    // Neither has heard of the other's as it writes.
    keep(&one, first, 7);
    keep(&two, second, 8);
    settle(&mut [&mut one, &mut two]);
    for page in [&one, &two] {
        let both = [first, second].map(|block| stands(page, block));
        assert_eq!(both, [Some(7), Some(8)], "neither is lost");
    }

    keep(&one, first, 9);
    keep(&two, first, 10);
    settle(&mut [&mut one, &mut two]);
    let [one, two] = [&one, &two].map(|page| stands(page, first));
    assert_eq!(one, two, "of two writes to one block, one stays in both");
}

test_editor!(PageRoot);

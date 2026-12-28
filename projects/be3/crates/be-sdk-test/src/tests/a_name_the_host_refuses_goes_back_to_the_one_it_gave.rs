use super::*;
use be_sdk_beui::{AccessLevel, BlockGraph, BlockQuery, LiveExt};

const SHOWN: Uuid = Uuid::from_u128(0x0b45);

thread_local! {
    static BLOCKS: RefCell<Option<BlockGraph>> = const { RefCell::new(None) };
}

/// Shows the name of a block it lists.
struct Naming;

#[component]
impl BeuiRoot for Naming {
    #[component]
    fn View(editor: Editor) -> Root {
        let blocks = editor.blocks();
        BLOCKS.replace(Some(blocks.clone()));
        let listed = blocks.blocks(BlockQuery::Block(SHOWN));
        let name = create_memo(move || {
            let _ = listed.read();
            blocks
                .info(SHOWN)
                .read()
                .and_then(|block| block.name())
                .unwrap_or_default()
        });
        view! {
            <Root>
                <Text @test_id={"name"}>{name}</Text>
            </Root>
        }
    }
}

fn named_by(access: AccessLevel) -> String {
    let host = EditorHost::default();
    host.set_editable(true);
    let mut test = BeuiTest::<Naming>::new(OwnedEditor::new(host, Uuid::new_v4()));
    let mut block = BlockInfo::new(SHOWN, Uuid::nil(), BlockParent::Root);
    block.set_name("Notes");
    block.access = access;
    test.store().add_block(block);
    test.settle();
    assert_eq!(test.label("name"), "Notes");
    let blocks = BLOCKS.take().expect("the editor was built");
    blocks
        .set_name(SHOWN, Some("Plans".to_owned()))
        .expect("the name is short enough");
    test.settle();
    test.label("name")
}

#[test]
fn a_name_the_host_refuses_goes_back_to_the_one_it_gave() {
    assert_eq!(named_by(AccessLevel::Edit), "Plans");
    assert_eq!(
        named_by(AccessLevel::View),
        "Notes",
        "a viewer renames nothing"
    );
}

test_editor!(Naming);

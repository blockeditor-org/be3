use super::*;
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use be_sdk_beui::{BlockTypeDescriptor, Press, watch_block_label};

const SHOWN: ChildTarget = ChildTarget {
    id: Uuid::from_u128(0x0b46),
    block_type: Uuid::from_u128(0x5e7c),
    view_block: None,
    editor: None,
};

struct Labelled;

#[component]
impl BeuiRoot for Labelled {
    #[component]
    fn View(editor: Editor) -> Root {
        let shown = watch_block_label(editor, create_memo(|| Some(SHOWN)));
        let name = create_memo(move || shown.with(|shown| shown.type_name.clone()));
        view! {
            <Root>
                <Text @test_id={"type"}>{name}</Text>
            </Root>
        }
    }
}

#[test]
fn a_link_names_its_blocks_type_once_the_types_come() {
    let owner = open(&Host::default(), Uuid::new_v4());
    let mut test = BeuiTest::<Labelled>::new(owner);
    let block = BlockInfo::new(SHOWN.id, SHOWN.block_type, BlockParent::Root);
    test.store().add_block(block);
    test.settle();
    assert_eq!(test.label("type"), SHOWN.block_type.to_string());

    test.block_types(vec![BlockTypeDescriptor {
        block_type: SHOWN.block_type,
        display_name: "Sketch".to_owned(),
        color: None,
        icon_codepoint: String::new(),
        children: Default::default(),
        press: Press::Open,
        plain_file: false,
        frozen: false,
    }]);
    test.settle();
    assert_eq!(test.label("type"), "Sketch");
}

test_editor!(Labelled);

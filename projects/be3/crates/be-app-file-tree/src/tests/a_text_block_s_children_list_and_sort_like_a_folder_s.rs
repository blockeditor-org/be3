use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockInfo, BlockParent, BlockTypeDescriptor, Catalog, ChildOperations, Press};
use be_type_workspace::{FolderContent, WorkspaceContent};

use super::*;

#[test]
fn a_text_block_s_children_list_and_sort_like_a_folder_s() {
    let (text_type, image_type) = (Uuid::from_u128(20), Uuid::from_u128(21));
    let holds = ChildOperations {
        add: true,
        delete: true,
        replace: true,
        reorder: true,
    };
    let kind = |block_type: Uuid, name: &str, children: ChildOperations, press: Press| {
        BlockTypeDescriptor {
            block_type,
            display_name: name.to_owned(),
            color: None,
            icon_codepoint: String::new(),
            children,
            press,
            plain_file: false,
            early: false,
        }
    };
    let essay = Uuid::from_u128(4);
    let figure = named_block(5, image_type, essay, "Figure");
    let appendix = named_block(6, text_type, essay, "Appendix");
    let chart = named_block(7, image_type, essay, "Chart");
    let mut text = BlockInfo::new(essay, text_type, BlockParent::Block(MY_FILES));
    text.set_name("Essay");
    text.references = vec![figure.id, appendix.id, chart.id];
    let mut fixture = page(text, vec![figure.clone(), appendix.clone(), chart.clone()]);
    fixture.test.catalog(Catalog {
        types: vec![
            kind(
                WorkspaceContent::CONTENT_TYPE,
                "Workspace",
                holds,
                Press::Zoom,
            ),
            kind(FolderContent::CONTENT_TYPE, "Folder", holds, Press::Zoom),
            kind(text_type, "Text", holds, Press::Open),
            kind(image_type, "Image", ChildOperations::default(), Press::Open),
        ],
        templates: Vec::new(),
        editors: Vec::new(),
    });
    fixture.settle();
    fixture.sort_by("kind");
    let top = |block: Uuid| fixture.row(block).top();
    assert!(
        top(chart.id) < top(figure.id) && top(figure.id) < top(appendix.id),
        "the text block's children are sorted by kind, then name: images before a text"
    );

    let row = fixture.row(chart.id);
    fixture.show_as("large-icons");
    assert_ne!(fixture.row(chart.id), row, "and shown as icons");
}

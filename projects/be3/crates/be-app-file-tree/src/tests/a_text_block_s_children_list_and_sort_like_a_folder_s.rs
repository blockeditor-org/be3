use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockInfo, BlockParent, BlockTypeDescriptor, Catalog, ChildOperations, Press};
use be_type_workspace::{FolderContent, WorkspaceContent};

use super::*;

#[test]
fn a_text_block_s_children_list_and_sort_like_a_folder_s() {
    let mut fixture = editor();
    let (text_type, image_type) = (Uuid::from_u128(20), Uuid::from_u128(21));
    let holds = ChildOperations {
        add: true,
        delete: true,
        replace: true,
        reorder: true,
    };
    let kind = |block_type: Uuid, name: &str, children: ChildOperations, press: Press| {
        BlockTypeDescriptor {
            block_type: block_type.into_bytes(),
            display_name: name.to_owned(),
            color: None,
            icon_codepoint: String::new(),
            children,
            press,
            plain_file: false,
            frozen: true,
        }
    };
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
    let essay = Uuid::from_u128(4);
    let figure = named_block(5, image_type, essay, "Figure");
    let appendix = named_block(6, text_type, essay, "Appendix");
    let chart = named_block(7, image_type, essay, "Chart");
    let mut text = BlockInfo::new(essay, text_type, BlockParent::Block(MY_FILES));
    text.set_name("Essay");
    text.references = vec![figure.id, appendix.id, chart.id];
    fixture.host.set_blocks(
        be_sdk_beui::BlockQuery::References(essay),
        vec![figure.clone(), appendix.clone(), chart.clone()],
    );
    my_files(&mut fixture, vec![text]);
    fixture.settle();

    fixture.open_menu(essay);
    fixture.click_item("View");
    fixture.click_item("Kind");
    expand(
        &mut fixture,
        &named_block(4, text_type, MY_FILES, "Essay"),
        vec![figure.clone(), appendix.clone(), chart.clone()],
    );
    let top = |block: Uuid| fixture.row(block).top();
    assert!(
        top(chart.id) < top(figure.id) && top(figure.id) < top(appendix.id),
        "the text block's children are sorted by kind, then name: images before a text"
    );

    fixture.open_menu(essay);
    fixture.click_item("View");
    fixture.click_item("Large icons");
    assert_eq!(
        fixture.test.label("file-tree.here"),
        "Essay",
        "icons show zoomed into the text block, which chose them from its row"
    );
    let (appendix_tile, chart_tile, figure_tile) = (
        fixture.row(appendix.id),
        fixture.row(chart.id),
        fixture.row(figure.id),
    );
    assert!(
        chart_tile.left() < figure_tile.left() && figure_tile.left() < appendix_tile.left(),
        "the icons keep the sort"
    );
}

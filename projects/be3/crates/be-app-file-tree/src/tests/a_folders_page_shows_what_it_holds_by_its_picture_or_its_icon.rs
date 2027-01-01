use be_sdk_beui::Preferences;
use be_sdk_beui::be_block_content::{BlockContent, THUMBHASH, Thumbhash};
use be_sdk_beui::beui::icons::Glyph;
use be_sdk_beui::beui::styled::{LOADING_GRACE, ThemeKind};
use be_sdk_beui::be_block::FILES_EDITOR;
use be_sdk_beui::{BlockTypeDescriptor, Catalog, PagePlace, Press};

use super::*;

const CHECKLIST: Uuid = Uuid::from_u128(0x71);
const CANVAS: Uuid = Uuid::from_u128(0x72);
const TEXT: Uuid = Uuid::from_u128(0x73);

/// The types, each with an icon and a colour of its own, and a template of each but the folder's.
pub(super) fn kinds() -> Catalog {
    use be_sdk_beui::beui::icons::{ICON_FILE_TEXT, ICON_FOLDER, ICON_LIST, ICON_PEN_TOOL};
    let kind = |block_type, name: &str, icon: Glyph, color, press| BlockTypeDescriptor {
        block_type,
        display_name: name.to_owned(),
        color: Some(color),
        icon_codepoint: icon.as_str().to_owned(),
        children: match press {
            Press::Zoom => HOLDS_BLOCKS,
            _ => Default::default(),
        },
        press,
        plain_file: false,
        early: false,
    };
    let made = |block_type, name: &str, icon: Glyph, common| be_sdk_beui::TemplateDescriptor {
        editor: block_type,
        template: "main".to_owned(),
        block_type,
        name: name.to_owned(),
        icon_codepoint: icon.as_str().to_owned(),
        category: be_sdk_beui::TemplateCategory::Regular,
        common: Some(common),
        file: None,
    };
    Catalog {
        types: vec![
            kind(WorkspaceContent::CONTENT_TYPE, "Workspace", ICON_FOLDER, [150, 160, 180], Press::Zoom),
            kind(FolderContent::CONTENT_TYPE, "Folder", ICON_FOLDER, [176, 120, 220], Press::Zoom),
            kind(CHECKLIST, "Checklist", ICON_LIST, [226, 92, 138], Press::Open),
            kind(CANVAS, "Canvas", ICON_PEN_TOOL, [196, 160, 52], Press::Open),
            kind(TEXT, "Text", ICON_FILE_TEXT, [226, 92, 138], Press::Open),
        ],
        templates: vec![
            made(TEXT, "Text", ICON_FILE_TEXT, 1),
            made(CANVAS, "Canvas", ICON_PEN_TOOL, 2),
            made(CHECKLIST, "Checklist", ICON_LIST, 3),
        ],
        editors: Vec::new(),
    }
}

/// A folder in My files, and what it holds.
fn house_move() -> (BlockInfo, Vec<BlockInfo>) {
    let mut folder = named_block(4, FolderContent::CONTENT_TYPE, MY_FILES, "House move");
    let mut flat = named_block(15, FolderContent::CONTENT_TYPE, folder.id, "Old flat");
    flat.references = vec![Uuid::from_u128(20), Uuid::from_u128(21)];
    let mut plan = named_block(11, CANVAS, folder.id, "Floor plan");
    let hash = vec![
        213, 7, 18, 29, 4, 103, 136, 119, 136, 136, 119, 136, 119, 136, 119, 120, 136, 4, 135, 112,
        247,
    ];
    let (width, height) = (320, 180);
    plan.metadata.insert(&THUMBHASH, &Thumbhash { hash, width, height });
    let mut movers = named_block(13, TEXT, Uuid::from_u128(40), "Things to tell the movers");
    movers.access = AccessLevel::View;
    let inside = vec![
        named_block(10, CHECKLIST, folder.id, "Packing list"),
        plan,
        movers,
        flat,
    ];
    folder.references = inside.iter().map(|block| block.id).collect();
    (folder, inside)
}

fn shown_at(size: Vec2) -> Fixture {
    let (folder, inside) = house_move();
    let flat = inside[3].clone();
    let above = files_workspace(&Host::default(), std::slice::from_ref(&folder));
    let mut fixture = page_shaped(folder.clone(), inside, |test| {
        for block in [
            above,
            folder,
            flat.clone(),
            named_block(20, TEXT, flat.id, "Meter readings"),
            named_block(21, CANVAS, flat.id, "Plan"),
        ] {
            test.store().add_block(block);
        }
        match size.x < 400.0 {
            true => test.with_size(size).on_phone(),
            false => test.with_size(size),
        }
    });
    fixture.test.catalog(kinds());
    fixture.test.hold(Some(PAGE_VIEW), EditorViewContent::default());
    fixture.settle();
    fixture
}

#[test]
fn a_folders_page_shows_what_it_holds_by_its_picture_or_its_icon() {
    for (width, named) in [(1360.0, "wide"), (560.0, "upright"), (390.0, "phone")] {
        for (theme, lit) in [
            (ThemeKind::Dark, "dark"),
            (ThemeKind::Light, "light"),
            (ThemeKind::EPaper, "on_e_paper"),
        ] {
            let mut fixture = shown_at(Vec2::new(width, 700.0));
            fixture.test.set_preferences(Preferences {
                theme,
                ..Preferences::default()
            });
            fixture.settle();
            for (size, shown) in [("comfortable", "rows"), ("large", "cards")] {
                fixture.show_as(size);
                fixture.test.step(vec![Input::PointerLeft]);
                // No picture comes.
                fixture.test.advance(LOADING_GRACE);
                fixture.settle();
                let named = format!("a_folders_page_{named}_as_{shown}_{lit}");
                fixture.test.snapshot(&named);
            }
        }
    }
}

#[test]
fn a_folders_page_tells_the_folders_above_it_and_opens_each() {
    let mut fixture = shown_at(Vec2::new(1360.0, 700.0));
    fixture.test.take_opens();
    fixture.test.click(format!("file-tree.path.{MY_FILES}"));
    fixture.settle();
    let opens = fixture.test.take_opens().into_iter();
    let opens: Vec<_> = opens.map(|open| (open.block_id, open.editor, open.page)).collect();
    assert_eq!(opens, [(MY_FILES, Some(FILES_EDITOR), Some(PagePlace::Over))]);
}

use be_sdk_beui::be_block;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{BlockInfo, BlockParent, ChildContent, FileFilter, Preferences, ThemeKind};
use be_type_workspace::FolderContent;

use super::*;

/// Kinds an update loses carry a mark that says so. Enter makes the first document with the name
/// typed, and the first kind called what is typed.
#[test]
fn new_offers_the_common_kinds_and_all_of_them_behind_more() {
    const LOST: &str = "Lost when the app updates";
    let phone = Vec2::new(390.0, 844.0);
    let made = |fixture: &Fixture<PickerRoot>| {
        let children = fixture.test.children();
        children.iter().find_map(|placed| match &placed.content {
            ChildContent::Creation { template, .. } => Some(template.clone()),
            _ => None,
        })
    };
    let card = Vec2::new(400.0, 520.0);
    for (named, size, sheet, theme) in [
        ("", card, None, ThemeKind::Dark),
        ("_on_a_phone", phone, Some(0), ThemeKind::Dark),
        ("_in_a_light_theme", card, None, ThemeKind::Light),
        ("_on_e_paper", card, None, ThemeKind::EPaper),
    ] {
        let (mut beside, _) = editor_sized(Some(size));
        let template = keep_a_template(&mut beside);
        let mut weekly = BlockInfo::new(template, TEMPLATE_TYPE, BlockParent::Unfiled);
        weekly.set_name("Weekly plan");
        beside.test.store().add_block(weekly);
        let (organization, account) = (beside.host.organization_id(), beside.host.account_id());
        let my_files = be_block::my_files(organization, account);
        let folder = Uuid::from_u128(0x0c01);
        let mut trips = BlockInfo::new(
            folder,
            FolderContent::CONTENT_TYPE,
            BlockParent::Block(my_files),
        );
        trips.set_name("Trips");
        let store = beside.test.store();
        store.add_block(trips);
        let mut files = store.block(my_files).expect("My files is there");
        files.references.push(folder);
        store.add_block(files);
        let mut kinds = early_catalog();
        let note = kinds.templates[0].clone();
        let kind = |name: &str, category| be_sdk_beui::TemplateDescriptor {
            template: name.to_lowercase(),
            name: name.to_owned(),
            category,
            block_type: SHOWN_TYPE,
            common: None,
            ..note.clone()
        };
        let regular = be_sdk_beui::TemplateCategory::Regular;
        kinds.templates.extend([
            kind("Image", regular),
            kind("Chess", be_sdk_beui::TemplateCategory::Game),
            kind("Sheet of music", regular),
        ]);
        kinds.templates[1].file = Some(FileFilter::new("Images", &["png"], &["image/*"]));
        for kind in &mut kinds.types {
            kind.color = (kind.block_type == TEMPLATE_TYPE).then_some([211, 126, 59]);
        }
        beside.test.catalog(kinds);
        let asked = || {
            let place = BlockParent::Block(folder);
            let mut picker = picking_with(&beside, making_in(place), BlockParent::Unfiled, sheet);
            if theme != ThemeKind::Dark {
                picker.test.set_preferences(Preferences {
                    theme,
                    ..Preferences::default()
                });
            }
            picker.test.settle();
            picker
        };

        let mut picker = asked();
        let note = format!("picker.new.{TEMPLATE_EDITOR}/main");
        let label = picker.test.accessible_label(&note).unwrap();
        assert!(
            picker.says("New in Trips") && label.contains(LOST),
            "{label}"
        );
        assert!(!picker.says("Chess") && !picker.says("Weekly plan"));
        picker
            .test
            .snapshot(&format!("new_offers_the_common_kinds{named}"));
        picker.test.click("picker.name");
        picker.test.type_text("Packing");
        picker.test.key(Key::Enter, Modifiers::NONE);
        picker.settle();
        picker.settle();
        assert_eq!(made(&picker).as_deref(), Some("main"));
        let commits = picker.test.take_child_commits();
        let names: Vec<_> = commits.into_iter().map(|(_, _, name)| name).collect();
        assert_eq!(names, [Some("Packing".to_owned())]);

        let mut picker = asked();
        more_kinds(&mut picker);
        let chess = format!("picker.kind.{TEMPLATE_EDITOR}/chess");
        assert!(picker.says("Games") && picker.says("Link something you have\u{2026}"));
        for said in ["From a file", "Weekly plan"] {
            assert!(picker.says(said), "{said}");
        }
        picker
            .test
            .snapshot(&format!("more_kinds_lists_them_all{named}"));
        picker.test.click("picker.search");
        picker.test.type_text("games");
        picker.settle();
        assert!(picker.test.shown(&chess) && !picker.says("Weekly plan"));
        for _ in 0.."games".len() {
            picker.test.key(Key::Backspace, Modifiers::NONE);
        }
        picker.test.type_text("mus");
        picker.settle();
        assert!(!picker.test.shown(&chess), "a word of its name begins so");
        picker.test.key(Key::Enter, Modifiers::NONE);
        picker.settle();
        picker.settle();
        assert_eq!(made(&picker).as_deref(), Some("sheet of music"));
    }
}

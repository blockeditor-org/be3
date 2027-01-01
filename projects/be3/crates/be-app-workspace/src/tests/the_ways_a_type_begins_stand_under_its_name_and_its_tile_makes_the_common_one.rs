use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{BlockInfo, BlockParent, ChildContent, SearchResults, TemplateCategory};

use super::*;

#[test]
fn the_ways_a_type_begins_stand_under_its_name_and_its_tile_makes_the_common_one() {
    let (mut beside, _) = editor_sized(Some(Vec2::new(400.0, 520.0)));
    let template = keep_a_template(&mut beside);
    let mut poster = BlockInfo::new(template, SHOWN_TYPE, BlockParent::Unfiled);
    poster.set_name("Poster");
    beside.test.store().add_block(poster);
    let mut types = catalog();
    let shown = types.types.iter_mut();
    for shown in shown.filter(|kind| kind.block_type == SHOWN_TYPE) {
        shown.display_name = "Canvas".to_owned();
    }
    let note = types.templates[0].clone();
    let begins = |name: &str, common| be_sdk_beui::TemplateDescriptor {
        template: name.to_lowercase(),
        block_type: SHOWN_TYPE,
        name: name.to_owned(),
        category: TemplateCategory::Beginning,
        common,
        ..note.clone()
    };
    types.templates.extend([
        begins("Vector drawing", None),
        begins("Mockup", Some(3)),
        begins("Raster drawing", None),
        // A page of a presentation is a canvas too, and no way one begins.
        be_sdk_beui::TemplateDescriptor {
            category: TemplateCategory::Template,
            ..begins("Blank page", None)
        },
        be_sdk_beui::TemplateDescriptor {
            category: TemplateCategory::Game,
            block_type: TEMPLATE_TYPE,
            ..begins("Chess", None)
        },
    ]);
    beside.test.catalog(types);
    let row = |name: &str| format!("picker.kind.{TEMPLATE_EDITOR}/{name}");
    let made = |picker: &Fixture<PickerRoot>| {
        let children = picker.test.children();
        children.iter().find_map(|placed| match &placed.content {
            ChildContent::Creation { template, .. } => Some(template.clone()),
            _ => None,
        })
    };

    let mut picker = picking(&beside, making_in(BlockParent::Root), BlockParent::Root);
    picker.settle();
    assert!(picker.says("Canvas") && !picker.says("Mockup"));
    picker
        .test
        .click(&format!("picker.new.{TEMPLATE_EDITOR}/mockup"));
    picker.settle();
    picker.settle();
    assert_eq!(made(&picker).as_deref(), Some("mockup"));

    let mut picker = picking(&beside, making_in(BlockParent::Root), BlockParent::Root);
    more_kinds(&mut picker);
    let top = |picker: &Fixture<PickerRoot>, id: &str| picker.test.rect_of(id).top();
    let under = [
        row("blank page"),
        row("mockup"),
        row("raster drawing"),
        row("vector drawing"),
        format!("picker.kind.{template}"),
        row("chess"),
    ]
    .map(|id| top(&picker, &id));
    assert!(under.is_sorted(), "{under:?}");
    picker
        .test
        .snapshot("the_ways_a_canvas_begins_stand_under_its_name");
    picker.test.click("picker.search");
    picker.test.type_text("canv");
    picker.settle();
    for name in ["mockup", "raster drawing", "vector drawing"] {
        assert!(picker.test.shown(&row(name)), "{name}");
    }
    assert!(!picker.test.shown(&row("blank page")));

    for (typed, makes) in [
        ("canvas", "mockup"),
        ("mock", "mockup"),
        ("vec", "vector drawing"),
    ] {
        let mut picker = picking(&beside, filter(), BlockParent::Root);
        picker.settle();
        let nothing = SearchResults::default();
        picker.host.set_search(typing(typed), nothing);
        picker.test.type_text(typed);
        picker.settle();
        assert_eq!(picker.says("Mockup"), typed == "mock", "{typed}");
        picker.test.key(Key::Enter, Modifiers::NONE);
        picker.settle();
        picker.settle();
        assert_eq!(made(&picker).as_deref(), Some(makes), "{typed}");
    }
}

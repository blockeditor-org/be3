use be_sdk_beui::Preferences;
use be_sdk_beui::beui::styled::ThemeKind;

use super::*;

const LARGE: Uuid = Uuid::from_u128(0x0a);
const CANVAS: Uuid = Uuid::from_u128(0x0b);
const SMALL: Uuid = Uuid::from_u128(0x0c);
const LISTED: Uuid = Uuid::from_u128(0x0d);

/// A text of a wide picture, a canvas, a small picture and a wide one in a list, `size` large.
fn shown_in(size: Vec2, phone: bool, theme: ThemeKind) -> BeuiTest<TextRoot> {
    let host = Host::default();
    host.set_editable(true);
    host.set_organization_id(ORGANIZATION_ID);
    let of = |id: Uuid, mut info: BlockInfo| {
        info.id = id;
        info
    };
    let blocks = vec![
        of(LARGE, picture([3000, 1000])),
        of(CANVAS, linked(Uuid::from_u128(7), "Canvas")),
        of(SMALL, picture([200, 120])),
        of(LISTED, picture([3000, 1000])),
    ];
    host.set_blocks(BlockQuery::References(BLOCK_ID), blocks);
    let shown = |name: &str, id: Uuid| {
        let url = block_url("https://example.com/", ORGANIZATION_ID, id);
        format!("![{name}]({url})")
    };
    let lines = [
        "A picture goes past the sides of the lines around it, which stay as they are.".to_owned(),
        shown("large.png", LARGE),
        "So does a canvas".to_owned(),
        shown("Canvas", CANVAS),
        "but for what is small".to_owned(),
        shown("small.png", SMALL),
        "- and one in a list starts where its item does".to_owned(),
        format!("  {}", shown("listed.png", LISTED)),
    ];
    let mut editor = BeuiTest::<TextRoot>::new(open(&host, BLOCK_ID)).with_size(size);
    if phone {
        editor = editor.on_phone();
    }
    editor.set_preferences(Preferences {
        theme,
        ..Preferences::default()
    });
    editor.hold(None, TextBlock::of(&lines.join("\n")));
    editor.run();
    for child in editor.every_child() {
        if matches!(child.content, ChildContent::Block { block_id, .. } if block_id == CANVAS) {
            editor.report_child(child.child, |status| {
                status.state.intrinsic = Some(Vec2::new(900.0, 300.0));
                status.preview = be_sdk_beui::ChildPreview::Label;
            });
        }
    }
    editor.run();
    editor
}

/// Where each block is from the left to the right, down the text.
fn sides(editor: &BeuiTest<TextRoot>) -> [(f32, f32); 4] {
    [0, 1, 2, 3].map(|widget| {
        let rect = editor.rect_of(&format!("text.embed.{widget}"));
        (rect.min.x, rect.max.x)
    })
}

/// Selects the line of the first block, and looks.
fn select_first(editor: &mut BeuiTest<TextRoot>) {
    let written = text(editor);
    let line = lines(&written)[1].clone();
    area(editor).select(line);
    editor.run();
}

#[test]
fn a_block_in_a_text_goes_to_the_edges_of_the_page_or_of_the_column() {
    let phone = Vec2::new(412.0, 915.0);
    let wide = Vec2::new(1100.0, 1100.0);
    for (theme, name) in [(ThemeKind::Dark, "dark"), (ThemeKind::Light, "light")] {
        let mut editor = shown_in(phone, true, theme);
        let start = carets(&mut editor)[0].expect("it is laid out").center().x;
        let [large, canvas, small, listed] = sides(&editor);
        assert_eq!([large, canvas], [(0.0, 412.0); 2], "the page's own edges");
        assert!((small.0 - start).abs() < 2.0, "{small:?} begins at {start}");
        assert_eq!(small.1 - small.0, 200.0);
        assert!(listed.0 > start + 10.0 && listed.1 == 412.0, "{listed:?}");
        editor.snapshot(&format!("blocks_in_a_text_on_a_phone_{name}"));
        select_first(&mut editor);
        assert_eq!(sides(&editor), [large, canvas, small, listed]);
        editor.snapshot(&format!("a_block_from_edge_to_edge_selected_{name}"));

        let mut editor = shown_in(wide, false, theme);
        let start = carets(&mut editor)[0].expect("it is laid out").center().x;
        let [large, canvas, small, listed] = sides(&editor);
        assert_eq!(large, canvas);
        assert!(0.0 < large.0 && large.0 < start - 5.0, "{large:?}");
        assert!(large.1 < wide.x);
        assert!((small.0 - start).abs() < 2.0, "{small:?} begins at {start}");
        assert!(
            (listed.0 - start).abs() < 2.0,
            "{listed:?} begins at {start}"
        );
        assert_eq!(listed.1, large.1);
        select_first(&mut editor);
        editor.snapshot(&format!("blocks_in_a_text_in_a_wide_window_{name}"));
    }

    // One that ends within the page from where the text begins stands there, and a wider one is
    // moved no further than it must be.
    for (wide, sides) in [
        (300, (12.0, 312.0)),
        (408, (4.0, 412.0)),
        (430, (0.0, 412.0)),
    ] {
        let (editor, _) = linking(picture([wide, 100]));
        let mut editor = editor.with_size(phone).on_phone();
        editor.run();
        let rect = editor.rect_of("text.embed.0");
        assert_eq!((rect.min.x, rect.max.x), sides, "{wide} wide");
    }

    // The page's edge is where the room beside a cutout begins.
    let cutout = beui::Sides::new(40.0, 0.0, 0.0, 0.0);
    let mut editor = shown_in(phone, true, ThemeKind::Dark).beneath(cutout);
    editor.run();
    assert_eq!(sides(&editor)[0], (40.0, 412.0));
    editor.snapshot("blocks_in_a_text_beside_a_cutout");
}

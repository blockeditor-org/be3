use be_sdk_beui::beui::native::painting::{Content, Punches, painting, previewed};
use be_sdk_beui::beui::styled::Root;
use be_sdk_beui::beui::{Direction, Input, Pos2, ScrollDelta, Vec2};
use be_sdk_beui::{ChildPreview, PreviewImage};

use super::*;

const ROWS: u128 = 120;
const ROW: f32 = 40.0;

struct PreviewsRoot;

#[component]
impl BeuiRoot for PreviewsRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        view! {
            <Root>
                <Scroll>
                    <VirtualList
                        value={(1..=ROWS).collect::<Vec<_>>()}
                        item_size=ROW
                    >|row: ReadSignal<u128>|
                        <PreviewRow editor row />
                    </VirtualList>
                </Scroll>
            </Root>
        }
    }
}

#[component]
fn PreviewRow(editor: Editor, row: ReadSignal<u128>) -> NodeId {
    let pictured = create_signal(false);
    let target =
        create_memo(move || block(row.get()).map(|block| ChildTarget::new(block, SLIDE_TYPE)));
    view! {
        <Frame height={Size::Custom(ROW)} @test_id={move || format!("row.{}", row.get())}>
            <List direction=Direction::Horizontal spacing=Space::None>
                <Frame width={Size::Custom(ROW)} height={Size::Custom(ROW)}>
                    <ChildBlock
                        editor
                        block={target}
                        mode=ChildMode::Preview
                        labelled=false
                        on_state={move |state: ChildState| {
                            pictured.set(matches!(state.preview, ChildPreview::Image(_)));
                        }}
                    />
                </Frame>
                <Show value={pictured}>
                    <Text @test_id={move || format!("row.{}.pictured", row.get())}>
                        "has a picture"
                    </Text>
                </Show>
            </List>
        </Frame>
    }
}

/// The block of `row`, which every fifth has none of, as one deleted; every fourth shows that of
/// the row before it.
fn block(row: u128) -> Option<Uuid> {
    match row {
        row if row.is_multiple_of(5) => None,
        row if row.is_multiple_of(4) => Some(Uuid::from_u128(row - 1)),
        row => Some(Uuid::from_u128(row)),
    }
}

/// Its picture: every seventh block has none.
fn picture(row: u128) -> Option<u64> {
    let block = block(row)?.as_u128();
    (!block.is_multiple_of(7)).then_some(block as u64)
}

fn answer(test: &mut BeuiTest<PreviewsRoot>) {
    test.report_children(|placement, status| {
        let ChildContent::Block { block_id, .. } = &placement.content else {
            panic!("a row places a block");
        };
        let block = Uuid::from_bytes(*block_id).as_u128();
        status.preview = match block.is_multiple_of(7) {
            true => ChildPreview::Label,
            false => ChildPreview::Image(PreviewImage {
                image: block as u64,
                width: 64,
                height: 64,
            }),
        };
    });
    test.step(Vec::new());
}

struct Shown {
    row: u128,
    picture: Option<u64>,
    says_pictured: bool,
    whole: bool,
}

fn shown(test: &BeuiTest<PreviewsRoot>) -> Vec<Shown> {
    let output = test.drawn().expect("the rows were drawn");
    let scale = output.pixels_per_point;
    let painting = painting(
        output,
        Vec2::new(4000.0, 4000.0),
        scale,
        Default::default(),
        Punches::Shown,
    )
    .expect("the rows can be painted");
    let mut pictures = Vec::new();
    for primitive in &painting.frame.primitives {
        let Content::Mesh(triangles) = &primitive.content else {
            continue;
        };
        for triangle in triangles {
            if let Some(image) = previewed(triangle.texture) {
                let [x, y] = triangle.corners[0].pos;
                pictures.push((Pos2::new(x / scale + 1.0, y / scale + 1.0), image));
            }
        }
    }
    let document = test.document();
    let view = document.viewport_rect();
    let rows = (1..=ROWS).filter_map(|row| {
        let rect = document.node_rect(document.find_test_id(&format!("row.{row}"))?)?;
        let within = pictures.iter().find(|(at, _)| rect.contains(*at));
        let says = document.find_test_id(&format!("row.{row}.pictured"));
        Some(Shown {
            row,
            picture: within.map(|(_, image)| *image),
            says_pictured: says.is_some(),
            whole: rect.top() >= view.top() && rect.bottom() <= view.bottom(),
        })
    });
    rows.collect()
}

/// From the very frame it is handed to another block, a row draws nothing of the last one's preview
/// and tells who placed it so, whether or not the next has one, or a block at all.
#[test]
fn a_list_row_handed_another_block_shows_no_preview_of_the_last() {
    let mut test = BeuiTest::<PreviewsRoot>::editing(Uuid::new_v4());
    test.run();
    answer(&mut test);
    test.run();
    test.step(vec![Input::PointerMoved(Pos2::new(100.0, 100.0))]);
    for step in 0..60 {
        let by = if step < 30 { -90.0 } else { 90.0 };
        test.step(vec![Input::Scroll(ScrollDelta::Pixels(Vec2::new(0.0, by)))]);
        for shown in shown(&test) {
            let (row, own) = (shown.row, picture(shown.row));
            assert!(
                shown.picture.is_none() || shown.picture == own,
                "row {row} draws {:?} as it comes",
                shown.picture
            );
            assert!(
                !shown.says_pictured || own.is_some(),
                "row {row} as it comes"
            );
        }
        answer(&mut test);
        for shown in shown(&test).iter().filter(|shown| shown.whole) {
            let own = picture(shown.row);
            assert_eq!(shown.picture, own, "row {}", shown.row);
            assert_eq!(shown.says_pictured, own.is_some(), "row {}", shown.row);
        }
    }
    let last = shown(&test);
    assert_eq!(last[0].row, 1, "it went down and came back");
}

test_editor!(PreviewsRoot);

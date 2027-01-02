use super::*;
use be_sdk_beui::BeuiRoot;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::TouchPhase;
use be_sdk_beui::testing::{self, GraphCommand, Host};

fn made(template: &str) -> Canvas {
    let host = Host::default();
    let (creation, _open) = testing::creation(&host, template);
    let id = testing::at_once(CanvasRoot::create_block(creation)).unwrap();
    let mut commands = host.take_graph_commands().into_iter();
    let content = commands.find_map(|command| match command {
        GraphCommand::Create {
            id: made,
            content: Some(content),
            ..
        } if made == id => Some(content.bytes),
        _ => None,
    });
    let content = content.expect("the canvas was created with content");
    CanvasContent::decode(&content).unwrap().root()
}

/// Each opens in its profile with the tool that suits it in hand, and a raster one on the layer it
/// starts with, as large as fits. What is drawn on already opens with the cursor.
#[test]
fn a_template_makes_an_empty_canvas_ready_for_what_one_makes() {
    let phone_size = Some(Vec2::new(390.0, 760.0));
    for (template, profile, tool) in [
        ("main", CanvasProfile::Prototyping, "Cursor"),
        ("vector", CanvasProfile::Vector, "Pen"),
        ("raster", CanvasProfile::Raster, "pencil"),
    ] {
        let canvas = made(template);
        assert_eq!(canvas.profile, profile);
        for (size, named) in [(None, ""), (phone_size, "_on_a_phone")] {
            let mut editor = open_sized(&canvas, false, &[], size);
            let held = |editor: &BeuiTest<CanvasRoot>, tool: &str| {
                pressed(editor, &format!("infinite-canvas.dock.tool.{tool}"))
            };
            assert!(held(&editor, tool), "{template}");
            editor.snapshot(&format!("a_new_{template}_canvas{named}"));

            let canvas = clear(&editor);
            let (from, to) = (canvas.center(), canvas.center() + Vec2::new(40.0, 0.0));
            match size {
                Some(_) => {
                    editor.fingers(TouchPhase::Start, &[(1, from)]);
                    editor.fingers(TouchPhase::Move, &[(1, from + (to - from) * 0.5)]);
                    editor.fingers(TouchPhase::Move, &[(1, to)]);
                    editor.fingers(TouchPhase::End, &[(1, to)]);
                }
                None => editor.drag(from, to),
            }
            editor.run();
            let drawn = editor.content::<CanvasContent>(None);
            let layers = rasters(&editor);
            match profile {
                CanvasProfile::Prototyping => assert!(entities(&editor).is_empty()),
                CanvasProfile::Vector => assert_eq!(entities(&editor).len(), 1),
                CanvasProfile::Raster => {
                    let [layer] = layers.as_slice() else {
                        panic!("it paints on the layer it starts with, not on {layers:?}");
                    };
                    assert!(painted(&raster_of(&editor, layer.id)) > 0);
                    let seen = editor.rect_of(&format!("infinite-canvas.entity.{}", layer.id));
                    let (width, room) = (seen.width(), canvas.size());
                    assert!(
                        width > room.x.min(room.y) * 0.6 && canvas.contains_rect(seen),
                        "all of it shows, as large as fits: {seen:?} in {canvas:?}"
                    );
                    zoom_at(&mut editor, from, 0.2);
                    editor.click("editor.zoom_fit");
                    editor.settle();
                    let fitted = editor.rect_of(&format!("infinite-canvas.entity.{}", layer.id));
                    assert!(
                        (fitted.min - seen.min).length() < 1.0
                            && (fitted.max - seen.max).length() < 1.0,
                        "Fit all shows it as it opened: {fitted:?}, not {seen:?}"
                    );
                }
            }
            if profile != CanvasProfile::Prototyping {
                let again = open_sized(&drawn.root(), false, &[], size);
                assert!(held(&again, "Cursor"), "{template}");
            }
        }
    }
}

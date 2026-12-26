use super::*;

const ROWS: usize = 200;

/// How many nodes the app's document told of in its last frame, whichever view they are in.
fn told(surface: &Driver<ModuleRunner>) -> usize {
    let output = surface.regions().runner.output().expect("a frame ran");
    output.accessibility_tree("", Vec2::ZERO).nodes.len() - 1
}

/// How many nodes `frame` sends its host.
fn sent(frame: &Frame) -> usize {
    let described = frame.description.as_ref();
    described.map_or(0, |description| description.tree.nodes.len())
}

#[test]
fn a_view_that_comes_goes_or_is_described_anew_costs_no_more_than_itself() {
    let _root = RootScope::new();
    let mut surface = launched(
        &EditorHost::default(),
        Windowed::new(|view| {
            let rows = if view.view.is_main() { ROWS } else { 1 };
            let items = view! {
                <ForEach value={(0..4).collect::<Vec<usize>>()}>|index: usize|
                    <styled::MenuItem label={format!("Item {index}")} on_click={|| {}} />
                </ForEach>
            };
            view! {
                <styled::ContextMenu items>
                    <styled::List spacing=styled::Space::None>
                        <ForEach value={(0..rows).collect::<Vec<usize>>()}>|row: usize|
                            <styled::Text>{format!("Row {row}")}</styled::Text>
                        </ForEach>
                    </styled::List>
                </styled::ContextMenu>
            }
        }),
    );
    let mut main = whole(100.0, 60.0);
    main.describe = Some(1);
    main.anchor_space = Some(be_sdk::AnchorSpace {
        to_host: be_sdk::HostTransform {
            origin: Pos2::ZERO,
            scale: Vec2::splat(1.0),
        },
        bounds: Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0)),
    });
    assert!(sent(&one(&mut surface, &main)) > ROWS);
    one(&mut surface, &main);
    assert_eq!(told(&surface), 0, "nothing changed");

    // A menu opens, as a view of its own framed after its owner, and closes.
    press_secondary(&mut surface, &main, pos2(90.0, 50.0));
    let opened = one(&mut surface, &main);
    let menu = anchored_shown(&main, &opened.anchored[0]);
    assert!(told(&surface) < 40, "{} as it opens", told(&surface));
    assert!(sent(&one_anchored(&mut surface, &menu)) > 4);
    let shown = one(&mut surface, &main);
    assert_eq!(told(&surface), 0, "nothing changed");
    assert_eq!(shown.anchored.len(), 1, "it is still open");
    let again = one_anchored(&mut surface, &menu);
    assert!(again.description.is_none(), "its host holds all of it");
    surface.dismiss_anchored(&main, &[menu.view.id]);
    one(&mut surface, &main);
    assert!(told(&surface) < 40, "{} as it closes", told(&surface));

    // A second view comes, is described anew, and goes.
    let mut second = preview();
    second.describe = Some(2);
    let frames = surface.frame(&[main.clone(), second.clone()]);
    assert!(told(&surface) < 40, "{} as it comes", told(&surface));
    let whole = sent(&frames[1]);
    assert!(whole > 1);
    surface.frame(&[main.clone(), second.clone()]);
    assert_eq!(told(&surface), 0);
    second.describe = Some(3);
    let frames = surface.frame(&[main.clone(), second.clone()]);
    assert_eq!(sent(&frames[1]), whole, "its new tree is sent whole");
    assert!(told(&surface) < 40, "{} described anew", told(&surface));
    one(&mut surface, &main);
    assert!(told(&surface) < 40, "{} as it goes", told(&surface));

    main.describe = Some(4);
    assert!(
        sent(&one(&mut surface, &main)) > ROWS,
        "the large one, asked for, is whole"
    );

    // One that goes takes its open menu along, so a menu is never described from halfway on.
    press_secondary(&mut surface, &main, pos2(90.0, 50.0));
    assert_eq!(one(&mut surface, &main).anchored.len(), 1);
    surface.frame(&[second]);
    assert!(one(&mut surface, &main).anchored.is_empty());
}

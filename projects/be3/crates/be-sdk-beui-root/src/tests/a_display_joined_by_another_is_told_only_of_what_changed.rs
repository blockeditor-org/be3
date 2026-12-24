use super::*;
use beui::Direction;
use beui::reactive::*;
use beui::styled::*;

/// `count` displays of 100 points side by side.
fn displays(count: u32) -> Canvas {
    let part = |surface: u32| CanvasPart {
        surface,
        area: Rect::from_min_size(
            Pos2::new((surface - 1) as f32 * 100.0, 0.0),
            Vec2::splat(100.0),
        ),
        raster: 1.0,
    };
    Canvas {
        size: (count * 100, 100),
        raster: 1.0,
        parts: (1..=count).map(part).collect(),
    }
}

/// What the last frame said of each display's tree, by the names of its nodes.
fn told(surface: &mut BeuiSurface) -> Vec<Vec<String>> {
    surface.frame();
    let trees = surface.take_descriptions();
    let names = |tree: OwnTree| {
        let nodes = tree.updates.into_iter().flat_map(|update| update.nodes);
        nodes
            .filter_map(|(_, node)| node.value().or(node.label()).map(str::to_owned))
            .collect()
    };
    trees.into_iter().map(names).collect()
}

#[test]
fn a_display_joined_by_another_is_told_only_of_what_changed() {
    let _scope = RootScope::new();
    let fonts = be_wasm_ops::encode(&Fonts::default());
    let root = BeuiRoot::new(&fonts, false, Duration::ZERO, Duration::ZERO).expect("a root");
    let mut surface = BeuiSurface::over(
        &root,
        4,
        displays(1),
        || {},
        move || {
            view! {
                <Root clear_color=ColorRole::Background>
                    <List direction=Direction::Horizontal spacing=Space::None>
                        <Frame width={Size::Custom(100.0)}>
                            <Text>"First"</Text>
                        </Frame>
                        <Frame width={Size::Custom(100.0)}>
                            <Text>"Second"</Text>
                        </Frame>
                    </List>
                </Root>
            }
        },
    )
    .expect("the surface shows");
    surface.set_describing(true);
    let first = told(&mut surface);
    assert!(first[0].contains(&"First".to_owned()), "{first:?}");

    surface.show_on(displays(2));
    assert_eq!(told(&mut surface), [vec![], vec!["Second".to_owned()]]);
    surface.show_on(displays(1));
    let left = told(&mut surface);
    assert!(!left[0].contains(&"First".to_owned()), "{left:?}");
}

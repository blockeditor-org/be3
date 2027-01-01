use super::*;

/// A surface whose layer is see-through paints as one group at the layer's opacity, as the
/// window composites it; an opaque one paints as it is.
#[test]
fn a_layer_paints_at_its_opacity() {
    let painting = Painting {
        frame: Frame {
            size: [10, 10],
            pixels_per_point: 1.0,
            background: [0; 4],
            primitives: vec![Primitive {
                clip: [0.0, 0.0, 10.0, 10.0],
                fade: Default::default(),
                rounds: Vec::new(),
                content: Content::Callback([0.0, 0.0, 10.0, 10.0]),
            }],
        },
        textures: BTreeMap::new(),
    };
    let layer = |opacity: f32| Layer {
        id: be_lib_layers::LayerId(1),
        surface: Surface::Root(0),
        size: (10, 10),
        transform: be_lib_layers::Affine::IDENTITY,
        clip: be_lib_geometry::Rect::from_min_max(
            be_lib_geometry::Pos2::ZERO,
            be_lib_geometry::pos2(10.0, 10.0),
        ),
        corner_radii: [0.0; 4],
        opacity,
        fill: None,
        effect: None,
        shown: true,
        held: false,
        keeps_finger: false,
        input: Default::default(),
    };
    let composed = |opacity| {
        compose(&[(layer(opacity), Some(Cow::Borrowed(&painting)))], |_| {
            None
        })
    };

    let faded = composed(0.4);
    let [
        Primitive {
            content: Content::Group(group),
            ..
        },
    ] = faded.frame.primitives.as_slice()
    else {
        panic!("a see-through layer paints one group: {faded:?}");
    };
    assert_eq!(group.opacity, 0.4);
    assert_eq!(group.primitives.len(), 1);

    let opaque = composed(1.0);
    assert!(
        matches!(
            opaque.frame.primitives.as_slice(),
            [Primitive {
                content: Content::Callback(_),
                ..
            }]
        ),
        "an opaque layer paints as it is"
    );
}

use super::*;

#[test]
fn a_placed_child_moves_its_placer_once_until_it_laid_out_with_the_move() {
    let mut cameras = kept(PanMode::TwoFinger);
    let child = EditorInstanceId(4);
    let layers = layers();
    let before = Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 50.0)));
    let ask = |cameras: &mut Cameras, laid: Option<Rect>| {
        cameras.keep(
            vec![spec(PanMode::TwoFinger)],
            vec![(3, child, ViewChange::Pan(vec2(10.0, 0.0)))],
            &[1, 3],
            |id| layers.iter().find(|layer| layer.id == id),
            move |_| laid,
            |_, _| None,
        );
        shown(cameras).map(|rect| rect.min.x)
    };
    assert_eq!(ask(&mut cameras, before), Some(110.0));
    assert_eq!(
        ask(&mut cameras, before),
        None,
        "asked again before it saw the first"
    );
    let after = Some(Rect::from_min_size(pos2(10.0, 0.0), vec2(100.0, 50.0)));
    assert_eq!(
        ask(&mut cameras, after),
        Some(120.0),
        "asked once it laid out with it"
    );
}

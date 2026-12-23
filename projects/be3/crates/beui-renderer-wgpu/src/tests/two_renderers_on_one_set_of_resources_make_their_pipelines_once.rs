use super::*;

/// Making pipelines compiles their shaders, which takes tens of milliseconds: a view that opens
/// draws with those of the views before it.
#[test]
fn two_renderers_on_one_set_of_resources_make_their_pipelines_once() {
    let instance = wgpu::Instance::default();
    let pipelines = || {
        let report = instance
            .generate_report()
            .expect("a native instance reports");
        report.hub.render_pipelines.num_allocated
    };
    let paint = |painter: &Painter| {
        painter.text(
            pos2(4.0, 4.0),
            "beui",
            FontId::proportional(24.0),
            Color32::WHITE,
        );
    };
    let mut first = Target::of(&instance, FORMAT);
    first.draw(Color32::BLACK, Repaint::Everything, paint);
    let made = pipelines();
    assert!(made > 0);

    let mut second = Target::sharing(&first);
    second.draw(Color32::BLACK, Repaint::Everything, paint);
    assert_eq!(pipelines(), made);
    assert!(
        second
            .read()
            .brightest(Rect::from_min_max(Pos2::ZERO, pos2(64.0, 40.0)))
            > 200
    );
}

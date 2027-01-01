use super::*;

/// The size taken back from the corners of its place is a hair off wherever that is: a card dragged
/// over a canvas would have its editor draw its picture anew all along.
#[test]
fn a_preview_that_moves_is_asked_for_at_the_same_size() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let mut child = up(7, ChildMode::Preview);
        child.placed = true;
        child.raster = 2.625;
        child.placement.intrinsic = Some(be_lib_geometry::vec2(1000.0, 900.0));
        shows(&child, &running("app", &[3]), EditorInstanceId(3));
        let size = be_lib_geometry::vec2(231.7, 208.53);
        let mut asked = (0..200).map(|step| {
            let corner = pos2(-40.3 + 1.37 * step as f32, 300.7 - 0.43 * step as f32);
            child.placement.rect = Rect::from_min_size(corner, size);
            drawn_at::settled(&child, Duration::from_millis(8 * step));
            *child.editor.asks.borrow_mut() = Some(PlaceAsk {
                placement: child.placement.clone(),
                raster: Some(child.raster),
                space: None,
            });
            child.editor.show(&Docks::default());
            let preview = child.editor.preview.borrow();
            preview.as_ref().expect("it is asked for").metrics
        });
        let first = asked.next().expect("it was placed");
        assert_eq!((first.pixel_width, first.pixel_height), (609, 548));
        assert_eq!(asked.find(|metrics| *metrics != first), None);
    });
}

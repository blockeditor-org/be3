//! The CSS that places a canvas for a layer of the frame's layer list (plans/host_as_platform_adapter.md,
//! The layer list), as the web's pages place their canvases (`web::canvases`).

use be_lib_layers::Layer;

/// The CSS that places a screen's canvas for `layer`, at `scale` CSS pixels per point, `order`
/// its place among the canvases it stacks with. It never sizes the canvas: the element keeps its
/// natural size, which is the backing store its worker last showed, and the matrix maps one of
/// its pixels as the layer's transform does, with the layer's clip in its own pixels. So the
/// browser never scales a canvas into a box of another size, even when the worker shows a
/// texture of a new size before the host hears of it: until then that texture still shows at its
/// own size, from the same corner. A root's canvases on the web are placed by it too (be-host's
/// `root::page`).
pub fn canvas_style(layer: &Layer, scale: f32, order: usize) -> Option<String> {
    let transform = layer.transform;
    let (per_x, per_y) = (transform.across() * scale, transform.down() * scale);
    let origin = transform.origin();
    if per_x.length() <= f32::EPSILON || per_y.length() <= f32::EPSILON {
        return None;
    }
    let radius = layer.corner_radius * scale / per_x.length();
    let [top_left, top_right, bottom_right, bottom_left] = layer
        .rounded()
        .map(|rounded| if rounded { radius } else { 0.0 });
    let clip = layer.clip;
    Some(format!(
        "transform:matrix({},{},{},{},{},{});\
         clip-path:xywh({}px {}px {}px {}px round {}px {}px {}px {}px);opacity:{};z-index:{order}",
        per_x.x,
        per_x.y,
        per_y.x,
        per_y.y,
        origin.x * scale,
        origin.y * scale,
        clip.min.x,
        clip.min.y,
        clip.width(),
        clip.height(),
        top_left,
        top_right,
        bottom_right,
        bottom_left,
        layer.opacity,
    ))
}


//! How a layer of a window (be-lib-layers) is drawn as a texture quad.

use be_lib_layers::Layer;
use be_lib_texture_quad::Quad;

/// The texture quad that draws `layer` (in the window's points) into a target at
/// `pixels_per_point`, whose top left is the window's `origin` (in the target's pixels): what it
/// shows of its surface, where, turned, faded and rounded as the layer says. Its clip is the
/// whole target.
pub fn quad(layer: &Layer, pixels_per_point: f32, origin: [f32; 2]) -> Quad {
    let transform = layer.transform;
    let (across, down) = (
        transform.across() * pixels_per_point,
        transform.down() * pixels_per_point,
    );
    // Upright and unflipped only: a turn of exactly half a circle has negative axes and goes
    // through the other arm as a rotation, so the scale is always positive and the rect never
    // has a negative size.
    let (scale, rotation) = match across.y == 0.0 && down.x == 0.0 && across.x > 0.0 && down.y > 0.0
    {
        true => ((across.x, down.y), 0.0),
        false => ((across.length(), down.length()), across.y.atan2(across.x)),
    };
    let clip = layer.clip;
    let center = transform.apply(clip.center());
    let center = [
        center.x * pixels_per_point - origin[0],
        center.y * pixels_per_point - origin[1],
    ];
    let half = [clip.width() * scale.0 * 0.5, clip.height() * scale.1 * 0.5];
    let (width, height) = (layer.size.0 as f32, layer.size.1 as f32);
    let radius = layer.corner_radius.max(0.0) * pixels_per_point;
    Quad {
        rect: [
            center[0] - half[0],
            center[1] - half[1],
            center[0] + half[0],
            center[1] + half[1],
        ],
        uv: [
            clip.min.x / width,
            clip.min.y / height,
            clip.max.x / width,
            clip.max.y / height,
        ],
        rotation,
        opacity: layer.opacity.clamp(0.0, 1.0),
        corner_radii: layer
            .rounded()
            .map(|rounded| if rounded { radius } else { 0.0 }),
        ..Quad::default()
    }
}

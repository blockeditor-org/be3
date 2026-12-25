use super::web::*;
use super::*;

#[test]
fn what_a_scroll_moved_on_a_surface_does_not_count_as_painted() {
    let mut gpu = gpu();
    let device = device(&mut gpu, Vec::new()).unwrap();
    let queue = gpu.gpu_device_queue(device);
    let context = canvas(&mut gpu, device, 0, (100, 100), Vec::new());
    let shown = gpu.gpu_canvas_context_get_current_texture(context);
    gpu.present(context, None);
    assert_eq!(
        gpu.take_painted(),
        100 * 100,
        "a first frame is painted whole"
    );

    let next = gpu.gpu_canvas_context_get_current_texture(context);
    let encoder = gpu.gpu_device_create_command_encoder(device, None);
    let mut copy = |from: u32, to: u32, height: u32| {
        let at = |texture: &GpuTexture, y| GpuTexelCopyTextureInfo {
            texture: GpuTexture(texture.0),
            mip_level: None,
            origin: Some(GpuOrigin3D {
                x: None,
                y: Some(y),
                z: None,
            }),
            aspect: None,
        };
        gpu.gpu_command_encoder_copy_texture_to_texture(
            encoder,
            at(&shown, from),
            at(&next, to),
            GpuExtent3D {
                width: 100,
                height: Some(height),
                depth_or_array_layers: None,
            },
        );
    };
    // A header left as it was, and a list scrolled under it.
    copy(0, 0, 20);
    copy(30, 20, 70);
    let commands = gpu.gpu_command_encoder_finish(encoder, None);
    gpu.gpu_queue_submit(queue, vec![commands]);
    let part = |y, height| CanvasRect {
        x: 0,
        y,
        width: 100,
        height,
    };
    gpu.present(context, Some(vec![part(90, 10), part(20, 70)]));
    assert_eq!(gpu.take_painted(), 100 * 10, "only the strip it uncovered");
    assert_eq!(gpu.take_painted(), 0);
}

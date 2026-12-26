use super::web::*;
use super::*;

#[test]
fn a_dropped_ticket_settles_nothing_and_only_a_dropped_map_is_still_waited_for() {
    let mut gpu = gpu();
    let device = device(&mut gpu, Vec::new()).unwrap();
    let module = module(&mut gpu, device, "@compute @workgroup_size(1) fn main() {}");
    let compiling = gpu.create_compute_pipeline_async(
        device,
        GpuComputePipelineDescriptor {
            compute: GpuProgrammableStage {
                module,
                entry_point: None,
                constants: None,
            },
            layout: GpuLayoutMode::Auto,
            label: None,
        },
    );
    let buffer = gpu.gpu_device_create_buffer(
        device,
        GpuBufferDescriptor {
            size: 8,
            usage: GpuBufferUsage::MAP_READ | GpuBufferUsage::COPY_DST,
            mapped_at_creation: None,
            label: None,
        },
    );
    let mapping = gpu.map_async(GpuBuffer(buffer.0), GpuMapMode::READ, None, None);
    // A waiting poll that is told both were dropped answers without them: it waits for the map
    // to finish, as a map dropped in WebGPU still maps its buffer, but not for the pipeline.
    let settled = gpu.poll(true, vec![compiling, mapping]);
    assert!(
        settled
            .iter()
            .all(|settled| ![compiling, mapping].contains(&settled.ticket)),
        "a dropped ticket settled: {settled:?}"
    );
    let later = gpu.poll(true, Vec::new());
    assert!(
        later.is_empty(),
        "nothing is left to settle, nor to wait for"
    );
    assert_eq!(
        gpu.gpu_buffer_get_mapped_range_get_with_copy(GpuBuffer(buffer.0), None, None)
            .ok(),
        Some(vec![0; 8]),
        "the dropped map still mapped its buffer"
    );
}

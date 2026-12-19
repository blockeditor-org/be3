use super::web::*;
use super::*;

/// A gpu under a test's rounds (`Gpu::pace`) delivers every completion it promised at the
/// app's next poll, waiting for what has not finished, so which poll hears it depends only on
/// the app's own steps; and it says how many it owes until then (`Gpu::outstanding`).
#[test]
fn a_paced_gpu_delivers_what_it_promised_at_the_next_poll() {
    for _ in 0..20 {
        let mut gpu = gpu();
        gpu.pace();
        let device = device(&mut gpu, Vec::new()).unwrap();
        let module = module(&mut gpu, device, "@compute @workgroup_size(1) fn main() {}");
        let _ = be_wasm_gpu_abi::embed::webgpu::Host::settle(&mut gpu, false, &[]);
        gpu.gpu_device_create_compute_pipeline_async(
            device,
            GpuComputePipelineDescriptor {
                compute: GpuProgrammableStage {
                    module,
                    entry_point: Some("main".to_owned()),
                    constants: None,
                },
                layout: GpuLayoutMode::Auto,
                label: None,
            },
            be_wasm_ops::local::Promise::new(7),
        );
        assert_eq!(gpu.outstanding(), 1, "the pipeline is owed until delivered");
        let settled = be_wasm_gpu_abi::embed::webgpu::Host::settle(&mut gpu, false, &[]);
        assert!(
            settled.iter().any(|settled| settled.ticket == 7),
            "the next poll, though it does not wait, delivers the pipeline"
        );
        assert_eq!(gpu.outstanding(), 0);
    }
}

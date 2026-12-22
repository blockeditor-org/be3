use be_wasm_gpu_abi::webgpu as web;

use super::*;

fn round_trips<A, W>(cases: impl Iterator<Item = A>)
where
    A: Convert<W> + Copy + PartialEq + std::fmt::Debug,
    W: TryConvert<A> + std::fmt::Debug,
{
    for case in cases {
        let converted: W = case.convert();
        let back = converted
            .try_convert()
            .expect("what the ABI names, wgpu names too");
        assert_eq!(back, case);
    }
}

#[test]
fn every_texture_and_vertex_format_comes_back_as_it_went() {
    // Each is a case's index, up to the last case's.
    // unsafe(memory)
    let textures = (0..=web::GpuTextureFormat::Astc12x12UnormSrgb as u8)
        .map(|case| unsafe { web::GpuTextureFormat::_lift(case) });
    round_trips::<_, wgpu::TextureFormat>(textures);
    // as above.
    // unsafe(memory)
    let vertices = (0..=web::GpuVertexFormat::Unorm8x4Bgra as u8)
        .map(|case| unsafe { web::GpuVertexFormat::_lift(case) });
    round_trips::<_, wgpu::VertexFormat>(vertices);
}

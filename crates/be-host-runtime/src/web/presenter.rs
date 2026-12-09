use crate::presenter::SurfacePresenter;

pub struct Presenter;

pub fn presenter(_device: &wgpu::Device, _queue: &wgpu::Queue) -> Result<Presenter, String> {
    Ok(Presenter)
}

impl SurfacePresenter for Presenter {
    type Frame = super::Frame;

    fn retain(&mut self, _slot: u32, _surfaces: &[u32]) {}

    fn release(&mut self, _slot: u32) {}
}

use super::web::*;
use super::*;

#[test]
fn a_surface_that_goes_takes_its_resting_texture_with_it() {
    let mut gpu = gpu();
    let device = device(&mut gpu, Vec::new()).unwrap();
    let context = canvas(&mut gpu, device, 0, (320, 200), Vec::new());
    for _ in 0..2 {
        let _ = current(&mut gpu, context);
        gpu.present(context, None);
    }
    let resting = gpu.surfaces[&0].resting.clone();
    assert!(resting.rests(), "one of its two rests between frames");
    gpu.surfaces.remove(&0);
    assert!(!resting.rests(), "nothing keeps it once the surface went");
}

use super::web::*;
use super::*;

#[test]
fn a_dropped_compilation_info_settles_nothing() {
    let mut gpu = gpu();
    let device = device(&mut gpu, Vec::new()).unwrap();
    let module = module(&mut gpu, device, "@compute @workgroup_size(1) fn main() {}");
    let dropped = gpu.get_compilation_info(module);
    let kept = gpu.get_compilation_info(module);
    let mut settled = gpu.poll(false, vec![dropped]);
    settled.extend(gpu.poll(true, Vec::new()));
    let tickets: Vec<u32> = settled.iter().map(|settled| settled.ticket).collect();
    assert_eq!(
        tickets,
        vec![kept],
        "only the info still waited for settles"
    );
}

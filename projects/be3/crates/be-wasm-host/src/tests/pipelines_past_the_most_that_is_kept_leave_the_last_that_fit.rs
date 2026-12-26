use super::kept_on_lavapipe::*;

#[test]
fn pipelines_past_the_most_that_is_kept_leave_the_last_that_fit() {
    let directory = directory("most-pipelines");
    let device = lavapipe(wgpu::Features::PIPELINE_CACHE);
    let mut first = begun(&device, &directory);
    makes(&device, &first);
    first.write();
    let fits = entries(&directory);
    assert_eq!(fits.len(), 1);

    first.most = 0;
    makes(&device, &first);
    first.write();
    assert_eq!(first.pipelines().made(&device.0).made, 2);
    assert_eq!(entries(&directory), fits, "a start's own first ones stay");

    let mut next = begun(&device, &directory);
    next.most = 0;
    makes(&device, &next);
    next.write();
    assert!(
        entries(&directory).is_empty(),
        "with earlier starts' among them, the next begins anew"
    );
}

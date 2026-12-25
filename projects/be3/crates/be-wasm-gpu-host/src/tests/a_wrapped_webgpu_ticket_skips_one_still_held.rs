use super::web::*;
use super::*;

#[test]
fn a_wrapped_webgpu_ticket_skips_one_still_held() {
    let mut gpu = gpu();
    let device = device(&mut gpu, Vec::new()).unwrap();
    // A device's `lost` waits for the app's whole life.
    let lost = gpu.lost(device);
    assert_eq!(lost, 3, "past the adapter's and the device's");
    gpu.wind_tickets(u32::MAX - 1);
    assert_eq!(gpu.web.ticket(), u32::MAX);
    assert_eq!(gpu.web.ticket(), 1, "0 is never one");
    assert_eq!(gpu.web.ticket(), 2);
    assert_eq!(gpu.web.ticket(), 4, "past the ticket still held");
}

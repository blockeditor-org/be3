use super::*;

/// A host whose server goes says it waits, offline, and goes on: asked to stop there, it does,
/// what the component wrote kept on the device.
#[test]
fn be_says_it_waits_while_offline_and_stops_there() {
    let device = Device::start();
    let block = device.make(CounterContent::CONTENT_TYPE);
    let hosted = Hosted::start(device.task(block, CounterContent::CONTENT_TYPE));
    hosted.tells("Hosting here now");
    device.server.stop();
    while !hosted
        .told
        .recv()
        .expect("it goes on hosting")
        .starts_with("Waiting: offline")
    {}
    hosted.stopper.stop();
    assert_eq!(hosted.ends().1, Ok(None));
}

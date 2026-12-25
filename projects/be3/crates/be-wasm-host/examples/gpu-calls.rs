//! What an app's per-draw wasi:webgpu calls cost, each on its own: be-wasm-guest-webgpu makes
//! each of them on a device that does nothing.

use std::time::{Duration, Instant};

use be_wasm_guest_webgpu::{NAMES, REPEATS};
use be_wasm_host::Host;

const GUEST: &[u8] = include_bytes!(env!("GUEST_WEBGPU_WASM"));
const STEPS: u32 = 20;

fn main() {
    for name in NAMES {
        let (fastest, mean) = measure(name);
        println!("{name}: fastest {fastest:.1} ns, mean {mean:.1} ns");
    }
}

fn measure(name: &str) -> (f64, f64) {
    let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
    let host = Host::new(device, queue).expect("the host should start");
    let mut app = host.load_bytes(GUEST).expect("the guest should load");
    app.start().expect("the guest should start");
    let mut step = || {
        app.deliver(vec![name.as_bytes().to_vec()]);
        let started = Instant::now();
        app.step().expect("the guest should step");
        started.elapsed()
    };
    // The first makes the device and compiles what the rest run.
    step();
    let mut fastest = Duration::MAX;
    let mut total = Duration::ZERO;
    for _ in 0..STEPS {
        let took = step();
        fastest = fastest.min(took);
        total += took;
    }
    let calls = f64::from(REPEATS);
    (
        fastest.as_nanos() as f64 / calls,
        total.as_nanos() as f64 / calls / f64::from(STEPS),
    )
}

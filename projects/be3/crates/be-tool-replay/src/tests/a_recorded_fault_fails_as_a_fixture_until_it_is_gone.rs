use be_host_recorder::Reports;
use be_sim_host::fixture::Fixture;
use be_wasm_host::{App, Host, tape::Heard};
use be_wasm_ops::{Carried, FrameHead, OpId, OpKind};

use crate::{Modules, fixture};

/// The calls the guests make, of no interface.
const ASKS: u32 = 0x0001_0001;
const ASKS_FIRST: u32 = 0x0001_0002;

fn start(op: OpId, method: u32) -> Vec<u8> {
    let head = FrameHead::Start {
        op,
        parent: None,
        method,
        kind: OpKind::Awaited,
    };
    head.frame(&Carried::default())
}

fn answer(op: OpId) -> Vec<u8> {
    FrameHead::Complete { op, error: None }.frame(&Carried::default())
}

/// A guest that makes `calls` as it starts, and as it is handed a frame sends it back, or, with the
/// fault, stops.
fn guest(calls: &[Vec<u8>], fault: bool) -> Vec<u8> {
    let (mut data, mut sends) = (String::new(), String::new());
    for (at, call) in calls.iter().enumerate() {
        let from = 256 * (at + 1);
        let bytes: String = call.iter().map(|byte| format!("\\{byte:02x}")).collect();
        data += &format!("(data (i32.const {from}) \"{bytes}\")");
        sends += &format!("(call $send (i32.const {from}) (i32.const {}))", call.len());
    }
    let handed = match fault {
        true => "(unreachable)",
        false => "(call $send (i32.load (i32.const 1028)) (i32.load (i32.const 1032)))",
    };
    let module = format!(
        r#"(module
            (import "be3:guest/host@0.1.0" "send" (func $send (param i32 i32)))
            (import "be3:guest/host@0.1.0" "receive" (func $receive (param i32)))
            (memory (export "memory") 1 4)
            {data}
            (func (export "cabi_realloc") (param i32 i32 i32 i32) (result i32) (i32.const 2048))
            (func (export "be3:guest/program@0.1.0#start") {sends})
            (func (export "be3:guest/program@0.1.0#shutdown"))
            (func (export "be3:guest/program@0.1.0#step")
                (call $receive (i32.const 1024))
                (if (i32.load8_u (i32.const 1024)) (then {handed})))
        )"#
    );
    wat::parse_str(module).expect("the guest is a module")
}

/// A build that makes another call first, and so numbers its calls otherwise, is given the answer
/// to the call the recorded one made.
#[test]
fn a_recorded_fault_fails_as_a_fixture_until_it_is_gone() {
    let directory = std::env::temp_dir().join(format!("fixture-{}", std::process::id()));
    std::fs::create_dir_all(directory.join("reports")).unwrap();
    std::fs::write(directory.join("reports/recording"), b"").unwrap();
    let faulty = guest(&[start(1, ASKS)], true);
    let reports = Reports::open(&directory);
    let heard = Heard::from(reports.recorder().expect("it records")).spawned(3);
    let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
    let host = Host::new(device, queue).unwrap().with_recorder(Some(heard));
    let mut app = host.load_bytes(&faulty).unwrap();
    app.start().unwrap();
    app.deliver(vec![answer(1)]);
    app.step().unwrap_err();
    drop(app);
    reports.finish();
    let mut logs = std::fs::read_dir(directory.join("reports/logs")).unwrap();
    let log = logs.next().expect("the guest was recorded").unwrap().path();
    assert!(logs.next().is_none(), "in one file");
    let file = ("log".to_owned(), std::fs::read(log).unwrap());
    let recording = be_host_recorder::unpack([file]).recording;
    let built = directory.join("build");
    std::fs::create_dir_all(&built).unwrap();
    std::fs::write(built.join("guest.wasm"), &faulty).unwrap();

    let exported = fixture(recording, &Modules::of("", vec![built]), None).unwrap();
    std::fs::remove_dir_all(&directory).unwrap();
    let read = Fixture::parse(&exported.json()).unwrap();
    let run = |module: Vec<u8>| {
        let load = move |host: &Host| -> Result<App, String> { host.load_bytes(&module) };
        read.run(load).unwrap()
    };
    let failure = run(faulty).failure.expect("the fault is there");
    assert!(failure.contains("unreachable"), "{failure}");
    let mut fixed = run(guest(&[start(1, ASKS_FIRST), start(2, ASKS)], false));
    assert_eq!(fixed.failure, None);
    assert_eq!(fixed.unasked, 0);
    assert_eq!(fixed.take_sent().last(), Some(&answer(2)));
}

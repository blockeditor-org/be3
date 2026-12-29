use super::*;
use crate::{
    large::Key,
    recorder::{Guest, Guests, Recorder, Writes},
};

/// What it is asked to write is taken by the test itself.
struct Unheard;

impl Writes for Unheard {
    fn write_soon(&self, _: Duration) {}
    fn left_out(&self) {}
    fn forget(&self, _: Vec<Arc<Guest>>, _: BTreeSet<Key>) {}
    fn failed(&self, _: &str, _: &str) {}
}

/// Its memory may hold it for good, so neither the recorder's thread copies it while it rests nor
/// it itself as its step ends, though it is due and was asked to before the secret came.
#[test]
fn a_guest_given_a_secret_is_never_copied() {
    let rests = Limits {
        due: 0,
        rests: Duration::ZERO,
        must: u64::MAX,
        long: u64::MAX,
        before: Duration::ZERO,
    };
    let never_rests = Limits {
        rests: Duration::from_secs(3600),
        must: 0,
        ..rests
    };
    let sends = |first: u8| format!("(i32.store8 (i32.const 7) (i32.const {first})) (call $send)");
    for limits in [rests, never_rests] {
        for (what, given, sent, copies) in [
            ("no secret", 0, 0, true),
            ("given one", 0x80, 0, false),
            ("says one may follow", 0, 0x40, false),
            ("sends one", 0, 0x80, false),
        ] {
            let guests = Arc::new(Guests::new(0, true));
            let recorder: Arc<dyn be_wasm_host::tape::Recorder> = Arc::new(Recorder {
                guests: Arc::clone(&guests),
                writes: Arc::new(Unheard),
            });
            let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
            let host = Host::new(device, queue).unwrap();
            let host = host.with_recorder(Some(recorder.into()));
            let mut app = host.load_bytes(&guest(&sends(sent))).unwrap();
            let written = || {
                let mut copied = false;
                guests.take(|guest, _, bytes, copy| {
                    guest.kept(bytes.len() as u64, &guests.larges);
                    copied |= copy;
                    true
                });
                copied
            };
            app.start().unwrap();
            assert!(!written());
            if limits.must == 0 {
                guests.copy_due(limits, || ());
            }
            app.deliver(vec![vec![given, 1, 2, 3]]);
            app.step().unwrap();
            guests.copy_due(limits, || ());
            let way = limits.must;
            assert_eq!(written(), copies, "{what}, past {way}");
        }
    }
}

use super::*;

/// be-wasm-guest-webgpu passes every shape the gpu's WIT uses through the guest bindings
/// generated from it, and the host's, on V8. It panics, naming what went wrong, unless all of it
/// answers as it should.
#[test]
fn a_guest_drives_wasi_webgpu_through_its_generated_bindings() {
    let mut app = host().load_bytes(WEBGPU).unwrap();
    app.start().unwrap();
    app.step().unwrap();
    assert_eq!(
        app.take_outbound(),
        vec![be_wasm_guest_webgpu::DONE.to_vec()]
    );
    assert_eq!(app.take_logged(), Vec::<String>::new());
}

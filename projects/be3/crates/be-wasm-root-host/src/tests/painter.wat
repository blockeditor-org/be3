;; The app be-wasm-root-testing's root spawns on a `PAINTS` frame, as the
;; tests' host ships it at `PAINTER_ENTRY`: a standalone app (no library,
;; no WASI) that paints through wasi:webgpu and be3:gpu/host, as
;; be-wasm-host's standalone.wat does.
;;
;; start asks for the adapter and a device, waiting for each through
;; be3:gpu/tickets, takes surface 7's (`PAINTED_SURFACE`) context and gives it a 4 by 4
;; rgba8unorm target. Its first step clears it in a render pass, presents
;; it and sends the frame [1]; later steps drop the surface's context and send
;; [2]. Its calls are flattened, and its parameters and results laid out in
;; memory, as the component model's canonical ABI says.
(module
  (import "wasi:webgpu/webgpu@0.3.0-rc.2" "get-gpu" (func $get_gpu (result i32)))
  (import "be3:gpu/tickets@0.1.0" "request-adapter" (func $request_adapter (param i32 i32 i32 i32 i32 i32 i32 i32 i32 i32 i32) (result i32)))
  (import "be3:gpu/tickets@0.1.0" "request-device" (func $request_device (param i32 i32 i32 i32 i32 i32 i32 i32 i32 i32 i32 i32 i32 i32) (result i32)))
  (import "be3:gpu/tickets@0.1.0" "poll" (func $poll (param i32 i32 i32 i32)))
  (import "wasi:webgpu/webgpu@0.3.0-rc.2" "[method]gpu-device.queue" (func $queue (param i32) (result i32)))
  (import "wasi:webgpu/webgpu@0.3.0-rc.2" "[method]gpu-canvas-context.configure" (func $configure (param i32 i32 i32 i32 i32 i32 i32 i32 i32 i32 i32 i32 i32 i32 i32)))
  (import "wasi:webgpu/webgpu@0.3.0-rc.2" "[method]gpu-canvas-context.get-current-texture" (func $current (param i32) (result i32)))
  (import "wasi:webgpu/webgpu@0.3.0-rc.2" "[method]gpu-texture.create-view" (func $create_view (param i32) (result i32)))
  (import "wasi:webgpu/webgpu@0.3.0-rc.2" "[method]gpu-device.create-command-encoder" (func $create_encoder (param i32 i32 i32 i32 i32) (result i32)))
  (import "wasi:webgpu/webgpu@0.3.0-rc.2" "[method]gpu-command-encoder.begin-render-pass" (func $begin (param i32) (result i32)))
  (import "wasi:webgpu/webgpu@0.3.0-rc.2" "[method]gpu-render-pass-encoder.end" (func $end (param i32)))
  (import "wasi:webgpu/webgpu@0.3.0-rc.2" "[method]gpu-command-encoder.finish" (func $finish (param i32 i32 i32 i32 i32) (result i32)))
  (import "wasi:webgpu/webgpu@0.3.0-rc.2" "[method]gpu-queue.submit" (func $submit (param i32 i32 i32)))
  (import "be3:gpu/host@0.1.0" "surface" (func $surface (param i32) (result i32)))
  (import "be3:gpu/host@0.1.0" "resize" (func $resize (param i32 i32 i32)))
  (import "be3:gpu/host@0.1.0" "present" (func $present (param i32 i32 i32 i32)))
  (import "wasi:webgpu/webgpu@0.3.0-rc.2" "[resource-drop]gpu-canvas-context" (func $drop_context (param i32)))
  (import "be3:guest/host@0.1.0" "send" (func $send (param i32 i32)))

  (memory (export "memory") 1)

  ;; create-view's parameters: the texture, set before the call, and no
  ;; descriptor.
  (data (i32.const 64) "\00\00\00\00" "\00")
  ;; begin-render-pass's parameters: the encoder, set before the call; a
  ;; list of one color attachment; and, all zero, no depth-stencil
  ;; attachment, occlusion query set, timestamp writes, max draw count or
  ;; label.
  (data (i32.const 256) "\00\00\00\00\00\00\00\00" "\00\02\00\00" "\01\00\00\00")
  ;; The attachment, an option that is some: its view, set before the call,
  ;; at 520; no depth slice or resolve target; at 544 some clear value,
  ;; (0, 0.5, 1, 1); and at 584 a load op of clear and a store op of store.
  (data (i32.const 512) "\01")
  (data (i32.const 544)
    "\01\00\00\00\00\00\00\00"
    "\00\00\00\00\00\00\00\00" "\00\00\00\00\00\00\e0\3f"
    "\00\00\00\00\00\00\f0\3f" "\00\00\00\00\00\00\f0\3f"
    "\01\00")
  ;; The frames it sends.
  (data (i32.const 112) "\01\02")

  (global $device (mut i32) (i32.const 0))
  (global $context (mut i32) (i32.const 0))
  (global $queue (mut i32) (i32.const 0))
  (global $painted (mut i32) (i32.const 0))
  (global $room (mut i32) (i32.const 4096))

  ;; Room for a result's lists, which nothing gives back.
  (func (export "cabi_realloc") (param $old i32) (param $old_size i32) (param $align i32) (param $size i32) (result i32)
    (local $at i32)
    (local.set $at
      (i32.and
        (i32.add (global.get $room) (i32.sub (local.get $align) (i32.const 1)))
        (i32.sub (i32.const 0) (local.get $align))))
    (global.set $room (i32.add (local.get $at) (local.get $size)))
    (local.get $at))

  ;; Polls until the host settles `ticket`, alone, with a handle in the
  ;; answer's case `case`, and answers it. poll writes its list's pointer and
  ;; length at 128; a settled has its ticket, its answer's case, then for both
  ;; cases asked for (option<own<gpu-adapter>> and result<own<gpu-device>, _>)
  ;; one more discriminant and the handle.
  (func $settled (param $ticket i32) (param $case i32) (param $held i32) (result i32)
    (local $at i32)
    (call $poll (i32.const 1) (i32.const 0) (i32.const 0) (i32.const 128))
    (if (i32.ne (i32.load (i32.const 132)) (i32.const 1)) (then unreachable))
    (local.set $at (i32.load (i32.const 128)))
    (if (i32.ne (i32.load (local.get $at)) (local.get $ticket)) (then unreachable))
    (if (i32.ne (i32.load8_u offset=4 (local.get $at)) (local.get $case)) (then unreachable))
    (if (i32.ne (i32.load8_u offset=8 (local.get $at)) (local.get $held)) (then unreachable))
    (i32.load offset=12 (local.get $at)))

  (func (export "be3:guest/program@0.1.0#start")
    (local $adapter i32)
    ;; With no options, whose own parts are zero: some adapter.
    (local.set $adapter
      (call $settled
        (call $request_adapter (call $get_gpu) (i32.const 0)
          (i32.const 0) (i32.const 0) (i32.const 0) (i32.const 0) (i32.const 0)
          (i32.const 0) (i32.const 0) (i32.const 0) (i32.const 0))
        (i32.const 0) (i32.const 1)))
    ;; With no descriptor: ok, a device.
    (global.set $device
      (call $settled
        (call $request_device (local.get $adapter) (i32.const 0)
          (i32.const 0) (i32.const 0) (i32.const 0) (i32.const 0) (i32.const 0)
          (i32.const 0) (i32.const 0) (i32.const 0) (i32.const 0)
          (i32.const 0) (i32.const 0) (i32.const 0))
        (i32.const 1) (i32.const 0)))
    (global.set $queue (call $queue (global.get $device)))
    (global.set $context (call $surface (i32.const 7)))
    (call $resize (global.get $context) (i32.const 4) (i32.const 4))
    ;; rgba8unorm is 21 in wasi:webgpu's gpu-texture-format, and nothing else
    ;; is given: no usage, view formats, color space, tone mapping or alpha mode.
    (call $configure (global.get $context) (global.get $device) (i32.const 21)
      (i32.const 0) (i32.const 0)
      (i32.const 0) (i32.const 0) (i32.const 0)
      (i32.const 0) (i32.const 0)
      (i32.const 0) (i32.const 0) (i32.const 0)
      (i32.const 0) (i32.const 0)))

  (func (export "be3:guest/program@0.1.0#step")
    (local $encoder i32)
    (if (global.get $painted)
      (then
        (if (global.get $context)
          (then
            (call $drop_context (global.get $context))
            (global.set $context (i32.const 0))))
        (call $send (i32.const 113) (i32.const 1))
        (return)))
    (i32.store (i32.const 64) (call $current (global.get $context)))
    (i32.store (i32.const 520) (call $create_view (i32.const 64)))
    (local.set $encoder
      (call $create_encoder (global.get $device) (i32.const 0) (i32.const 0) (i32.const 0) (i32.const 0)))
    (i32.store (i32.const 256) (local.get $encoder))
    (call $end (call $begin (i32.const 256)))
    (i32.store (i32.const 144)
      (call $finish (local.get $encoder) (i32.const 0) (i32.const 0) (i32.const 0) (i32.const 0)))
    (call $submit (global.get $queue) (i32.const 144) (i32.const 1))
    (call $present (global.get $context) (i32.const 0) (i32.const 0) (i32.const 0))
    (global.set $painted (i32.const 1))
    (call $send (i32.const 112) (i32.const 1)))

  (func (export "be3:guest/program@0.1.0#shutdown"))
)

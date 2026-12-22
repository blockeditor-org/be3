;; A pure guest that breaks the canonical ABI as its first frame's one byte says
;; (be_wasm_canonical::unruly), run natively by be-wasm-host's tests and in the browser by
;; be-wasm-root-web-testing's, so both hosts stop it alike.
(module
    (import "be3:guest/host@0.1.0" "send" (func $send (param i32 i32)))
    (import "be3:guest/host@0.1.0" "receive" (func $receive (param i32)))
    (import "be3:guest/host@0.1.0" "wake" (func $wake))
    (import "be3:guest/host@0.1.0" "panic" (func $panic (param i32 i32)))
    (memory (export "memory") 1)
    (global $rule (mut i32) (i32.const 0))
    (data (i32.const 100) "\ffbroken")
    (func (export "cabi_realloc") (param i32 i32 i32 i32) (result i32)
        (if (i32.eq (global.get $rule) (i32.const 2)) (then (return (i32.const 65536))))
        (if (i32.eq (global.get $rule) (i32.const 3)) (then unreachable))
        (if (i32.eq (global.get $rule) (i32.const 4)) (then (call $wake)))
        ;; Room in a page the memory did not have when the host was called.
        (if (i32.eq (global.get $rule) (i32.const 6))
            (then (return (i32.mul (memory.grow (i32.const 1)) (i32.const 65536)))))
        (i32.const 1024))
    (func (export "be3:guest/program@0.1.0#start"))
    (func (export "be3:guest/program@0.1.0#step")
        (block $done
            (loop $next
                (call $receive (i32.const 1000))
                (br_if $done (i32.eqz (i32.load8_u (i32.const 1000))))
                (if (i32.eqz (global.get $rule))
                    (then
                        (global.set $rule (i32.load8_u (i32.load (i32.const 1004))))
                        (if (i32.eq (global.get $rule) (i32.const 1))
                            (then (call $receive (i32.const 1002))))
                        (if (i32.eq (global.get $rule) (i32.const 5))
                            (then (call $panic (i32.const 100) (i32.const 7)))))
                    (else (call $send (i32.load (i32.const 1004)) (i32.load (i32.const 1008)))))
                (br $next))))
    (func (export "be3:guest/program@0.1.0#shutdown")))

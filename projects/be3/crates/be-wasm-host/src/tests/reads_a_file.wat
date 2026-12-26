;; A pure guest that would read a file, which no host of one answers.
(module
    (import "wasi_snapshot_preview1" "fd_write" (func (param i32 i32 i32 i32) (result i32)))
    (import "wasi_snapshot_preview1" "fd_read" (func (param i32 i32 i32 i32) (result i32)))
    (import "be3:guest/host@0.1.0" "send" (func (param i32 i32)))
    (memory (export "memory") 1)
    (func (export "be3:guest/program@0.1.0#start"))
    (func (export "be3:guest/program@0.1.0#step"))
    (func (export "be3:guest/program@0.1.0#shutdown")))

#[be_wasm_ops::interface(package = "be3:test", network)]
mod counts {
    pub trait Counts {
        fn count() -> Watch<u32>; //~ ERROR only a guest watches its host
    }
}

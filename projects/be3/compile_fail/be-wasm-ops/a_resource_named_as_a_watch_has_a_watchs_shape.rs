#[be_wasm_ops::interface(package = "be3:test")]
mod counts {
    #[resource]
    pub trait CountWatch { //~ ERROR `CountWatch` is named as a watch
        #[constructor]
        fn new();
        async fn next(&self, since: u32) -> u32;
    }
}

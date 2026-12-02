//! A protocol `#[interface]` defines (be-wasm-interface), with each kind of function it takes:
//! calls answered with a value, a `Result` or nothing, a secret argument, a stream, and a
//! resource with a constructor and methods; and tests of the guest calls and the host's `Call`
//! it generates.

#[be_wasm_ops::interface(package = "be3:interface-test")]
pub mod shelf {
    use be_wasm_schema::Schema;

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Cover {
        pub title: String,
        pub image: Vec<u8>,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub enum Missing {
        Unknown,
        Lent { to: String },
        #[schema(unknown)]
        Other(be_wasm_schema::UnknownVariant),
    }

    pub trait Shelf {
        /// A book's cover, or why there is none.
        async fn cover(title: String) -> Result<Cover, Missing>;
        /// Unlocks the shelf; nothing to answer.
        async fn unlock(#[secret] code: Vec<u8>);
        /// A book's pages, one at a time.
        fn pages(title: String) -> Stream<Vec<u8>>;
    }

    #[resource]
    pub trait Book {
        #[constructor]
        fn new(title: String);
        /// The page at `at`, none past the last.
        async fn read(&self, at: u32) -> Option<String>;
    }
}

#[cfg(test)]
mod tests;

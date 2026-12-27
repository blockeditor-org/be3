use std::path::Path;

use proc_macro2::{Ident, TokenStream};
use quote::quote;
use syn::{
    LitStr, Token, braced,
    parse::{Parse, ParseStream},
};

mod generate;
mod guest;
mod world;

use world::Wit;

struct Options {
    wit: Wit,
    /// The host's: where the types it shares with the guest are, and the module it is made in.
    host: Option<(syn::Path, Ident)>,
}

impl Parse for Options {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let content;
        braced!(content in input);
        let (mut path, mut world, mut types, mut within) = (None, None, None, None);
        while !content.is_empty() {
            let key: Ident = content.parse()?;
            content.parse::<Token![:]>()?;
            match key.to_string().as_str() {
                "path" => path = Some(content.parse::<LitStr>()?.value()),
                "world" => world = Some(content.parse::<LitStr>()?.value()),
                "types" => types = Some(content.parse()?),
                "within" => within = Some(content.parse()?),
                other => {
                    return Err(syn::Error::new(
                        key.span(),
                        format!("unknown option `{other}`"),
                    ));
                }
            }
            if !content.is_empty() {
                content.parse::<Token![,]>()?;
            }
        }
        let needed = |name: &str| content.error(format!("`{name}` is needed"));
        Ok(Self {
            wit: Wit {
                path: path.ok_or_else(|| needed("path"))?,
                world: world.ok_or_else(|| needed("world"))?,
            },
            host: types.zip(within),
        })
    }
}

/// The host's side of every interface a WIT world imports, in the canonical ABI
/// (be-wasm-canonical), from `path`, a directory of WIT from `CARGO_MANIFEST_DIR`. It is invoked in the module
/// `within`, at its crate's root, where it generates:
///
/// - a module per interface, by its name, with its resources (`GpuBuffer(u32)`, the host's own
///   name for an object, never the guest's handle), the types that hold one, and a `Host` trait
///   of its functions: `resource_method`, `resource_new` and `resource_drop`, or a function's own
///   name. A type that holds no handle is the guest's own, which wit-bindgen generated in the
///   module of the same name in `types`, so both sides share it. A handle a parameter owns is the
///   host's to drop, as one it answers is the guest's. A resource's `NAME` is its WIT's, and
///   `names` holds each import's, as `Guest::host` is told it;
/// - `glue`, a function per import that lifts, calls the `Host` and lowers;
/// - `exports`, a module per interface the world exports, with the name each function has in the
///   guest;
/// - `<world>_imports!`, which hands a macro every import: its glue, its module and name, the two
///   as `module#name`, whether its result may hold lists (`be_wasm_canonical::Guest::owe`), which
///   of its core parameters are or may be pointers, a bit each, and its core signature.
///
/// A function that waits is left out, as `guest!` leaves it out.
#[proc_macro]
pub fn host(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    expand(input, |options, root| {
        let (types, within) = options
            .host
            .as_ref()
            .ok_or("`types` and `within` are needed")?;
        generate::generate(&options.wit, types, within, root)
    })
}

/// A guest's bindings to a WIT world, which wit-bindgen generates from `world` of `path`, a
/// directory of WIT from `CARGO_MANIFEST_DIR`.
///
/// It is wit-bindgen's own `generate!` but for two things. It names no file by its absolute path,
/// which that one does and which makes a crate differ by the directory it was compiled in, so
/// that crates compiled apart do not link. And it leaves out every function that waits, being
/// `async` or passing a future or a stream, until the ABI those are lowered with settles
/// (projects/be3/plans/deferred/wasi_webgpu_async.md).
#[proc_macro]
pub fn guest(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    expand(input, |options, root| guest::generate(&options.wit, root))
}

fn expand(
    input: proc_macro::TokenStream,
    generate: impl FnOnce(&Options, &Path) -> Result<TokenStream, String>,
) -> proc_macro::TokenStream {
    let input = TokenStream::from(input);
    let options: Options = match syn::parse2(quote! { { #input } }) {
        Ok(options) => options,
        Err(error) => return error.to_compile_error().into(),
    };
    let generated = std::env::var("CARGO_MANIFEST_DIR")
        .map_err(|_| "CARGO_MANIFEST_DIR is not set".to_owned())
        .and_then(|root| generate(&options, Path::new(&root)));
    match generated {
        Ok(tokens) => tokens.into(),
        Err(error) => quote! { ::core::compile_error!(#error); }.into(),
    }
}

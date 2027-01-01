//! What `submit` builds before it hands a task in: the fixes of the crates the task changed, and
//! the tests of those and of the crates that name what it changed
//! (projects/monorepo/buck/dev/changed.bxl).

use std::{
    collections::{BTreeMap, BTreeSet},
    process::Command,
};

use proc_macro2::{TokenStream, TokenTree};
use quote::ToTokens as _;
use syn::{ImplItem, Item, TraitItem, Visibility, visit_mut::VisitMut};

use crate::{
    Result,
    git::Git,
    run::{excerpt, failed_packages},
};

const BUILD: [&str; 5] = [
    "bxl",
    "--keep-going",
    "-M",
    "none",
    "//projects/monorepo/buck/dev/changed.bxl:main",
];

/// Fails with what buck2 says unless all of it builds in `checkout`, whose HEAD is what changed
/// since `base`.
pub fn builds(checkout: &Git, base: &str) -> Result<()> {
    let files = checkout.changed(base, "HEAD")?;
    let changed: BTreeSet<&str> = files.iter().filter_map(|file| crate_of(file)).collect();
    let is_there = |krate: &&str| checkout.root.join(krate).join("BUCK").is_file();
    let changed: BTreeSet<&str> = changed.into_iter().filter(is_there).collect();
    if changed.is_empty() {
        return Ok(());
    }

    let sources = |commit: &str| {
        let shown = files
            .iter()
            .filter(|file| file.ends_with(".rs") && crate_of(file).is_some())
            // One that is not there before, or after, declared nothing then.
            .filter_map(|file| {
                let text = checkout.run(&["show", &format!("{commit}:{file}")]);
                Some((file.as_str(), text.ok()?))
            });
        interface(shown)
    };
    let names = differing(&sources(base), &sources("HEAD"));
    let every = checkout.run(&["ls-files", "projects/*/crates/*.rs"])?;
    let naming: BTreeSet<&str> = every
        .lines()
        .filter(|file| {
            std::fs::read_to_string(checkout.root.join(file)).is_ok_and(|text| {
                text.split(|letter: char| !letter.is_alphanumeric() && letter != '_')
                    .any(|word| names.contains(word))
            })
        })
        .filter_map(crate_of)
        .collect();

    let mut arguments = BUILD.to_vec();
    arguments.push("--");
    arguments.extend(changed.iter().flat_map(|krate| ["--crate", krate]));
    let others = naming.difference(&changed);
    arguments.extend(others.flat_map(|krate| ["--naming", krate]));
    let output = Command::new("sh")
        .arg("scripts/buck")
        .args(&arguments)
        .current_dir(&checkout.root)
        .output()
        .map_err(|error| format!("scripts/buck: {error}"))?;
    if output.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&output.stderr);
    let failed = Vec::from_iter(failed_packages(&said)).join(", ");
    let why = if failed.is_empty() {
        "the build below did not get as far as what the branch changed".to_owned()
    } else {
        format!("these do not build, and would not in CI: {failed}")
    };
    Err(format!(
        "nothing was handed in: {why}\n\n{}\nTo see all of it, in {}: ./scripts/buck {}",
        excerpt(&said),
        checkout.root.display(),
        arguments.join(" ")
    ))
}

/// The directory of the crate a file of the repository is of.
fn crate_of(file: &str) -> Option<&str> {
    let (end, _) = file.match_indices('/').nth(3)?;
    let krate = &file[..end];
    let mut parts = krate.split('/');
    (parts.next() == Some("projects") && parts.nth(1) == Some("crates")).then_some(krate)
}

/// What others can name of Rust files, and where and how each name is declared, without functions'
/// bodies and documentation. Those break nobody, but for what a macro expands to, which is left
/// to CI.
pub type Interface = BTreeMap<String, BTreeSet<String>>;

pub fn interface<'a>(files: impl Iterator<Item = (&'a str, String)>) -> Interface {
    let mut interface = Interface::new();
    for (path, text) in files {
        // What does not parse fails as its own crate is built.
        if let Ok(mut file) = syn::parse_file(&text) {
            Bare.visit_file_mut(&mut file);
            declare(path, &file.items, &mut interface);
        }
    }
    interface
}

/// The names whose declarations are not the same in both.
pub fn differing(before: &Interface, after: &Interface) -> BTreeSet<String> {
    let names = before.keys().chain(after.keys());
    let differ = names.filter(|name| before.get(*name) != after.get(*name));
    differ.cloned().collect()
}

/// Empties functions and takes off what documents items.
struct Bare;

impl VisitMut for Bare {
    fn visit_attributes_mut(&mut self, attributes: &mut Vec<syn::Attribute>) {
        attributes.retain(|attribute| !attribute.path().is_ident("doc"));
    }

    fn visit_block_mut(&mut self, block: &mut syn::Block) {
        block.stmts.clear();
    }
}

/// Adds what `items` declare in the module `place`, a file or one inside it.
fn declare(place: &str, items: &[Item], interface: &mut Interface) {
    let mut add = |name: &dyn ToString, said: TokenStream| {
        let said = format!("{place}: {said}");
        interface.entry(name.to_string()).or_default().insert(said);
    };
    let public = |visibility: &Visibility| matches!(visibility, Visibility::Public(_));
    let mut inner = Vec::new();
    for item in items {
        let (visibility, name) = match item {
            Item::Const(item) => (&item.vis, &item.ident),
            Item::Enum(item) => (&item.vis, &item.ident),
            Item::Fn(item) => (&item.vis, &item.sig.ident),
            Item::Static(item) => (&item.vis, &item.ident),
            Item::Struct(item) => (&item.vis, &item.ident),
            Item::Trait(item) => (&item.vis, &item.ident),
            Item::Type(item) => (&item.vis, &item.ident),
            Item::Union(item) => (&item.vis, &item.ident),
            Item::Mod(item) => {
                let inside = item.content.iter();
                inner.extend(inside.map(|(_, items)| (format!("{place}::{}", item.ident), items)));
                (&item.vis, &item.ident)
            }
            Item::Use(item) if public(&item.vis) => {
                for name in idents(item.tree.to_token_stream()) {
                    add(&name, item.to_token_stream());
                }
                continue;
            }
            Item::Macro(item) => {
                if let Some(name) = &item.ident {
                    add(name, item.to_token_stream());
                }
                continue;
            }
            Item::Impl(item) => {
                let mut head = item.clone();
                head.items.retain(|item| !matches!(item, ImplItem::Fn(_)));
                if let Some((_, implemented, _)) = &item.trait_ {
                    for name in idents(implemented.to_token_stream()) {
                        add(&name, head.to_token_stream());
                    }
                }
                // Without a receiver it is called by its type's name, and its own may be as common
                // as `new`.
                let of = idents(item.self_ty.to_token_stream());
                for item in &item.items {
                    match item {
                        ImplItem::Const(item) if public(&item.vis) => {
                            for name in &of {
                                add(name, item.to_token_stream());
                            }
                        }
                        ImplItem::Fn(item) if public(&item.vis) => {
                            if item.sig.receiver().is_some() {
                                add(&item.sig.ident, item.to_token_stream());
                            } else {
                                for name in &of {
                                    add(name, item.to_token_stream());
                                }
                            }
                        }
                        _ => {}
                    }
                }
                continue;
            }
            _ => continue,
        };
        if !public(visibility) {
            continue;
        }
        match item {
            Item::Mod(item) => add(name, item.vis.to_token_stream()),
            Item::Trait(item) => {
                for item in &item.items {
                    if let TraitItem::Fn(item) = item
                        && item.sig.receiver().is_some()
                    {
                        add(&item.sig.ident, item.to_token_stream());
                    }
                }
                add(name, item.to_token_stream());
            }
            Item::Struct(item) => {
                for field in item.fields.iter().filter(|field| public(&field.vis)) {
                    if let Some(name) = &field.ident {
                        add(name, field.to_token_stream());
                    }
                }
                add(name, item.to_token_stream());
            }
            _ => add(name, item.to_token_stream()),
        }
    }
    for (place, items) in inner {
        declare(&place, items, interface);
    }
}

fn idents(tokens: TokenStream) -> Vec<String> {
    let idents = tokens.into_iter().flat_map(|token| match token {
        TokenTree::Ident(ident) => vec![ident.to_string()],
        TokenTree::Group(group) => idents(group.stream()),
        _ => Vec::new(),
    });
    idents.collect()
}

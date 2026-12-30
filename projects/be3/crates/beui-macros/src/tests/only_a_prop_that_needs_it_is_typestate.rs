use super::*;

#[test]
fn only_a_prop_that_needs_it_is_typestate() {
    let expanded = expand_component(syn::parse_quote! {
        fn Shown<T>(
            #[prop(default = 0)] held: u32,
            required: u32,
            #[prop(default = None)] generic: Option<T>,
            #[prop(default = Children::default())] children: Children<Node>,
        ) -> Node {
            Node
        }
    })
    .unwrap()
    .to_string();

    assert!(!expanded.contains("PropHeld"));
    for needed in ["PropRequired", "PropGeneric", "PropChildren"] {
        assert!(expanded.contains(needed), "{needed}");
    }
}

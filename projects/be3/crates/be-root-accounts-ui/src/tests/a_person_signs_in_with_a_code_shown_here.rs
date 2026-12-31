use super::*;

/// Signing in shows the page's address and its code, to copy, and as a code to scan but on a
/// phone.
#[test]
fn a_person_signs_in_with_a_code_shown_here() {
    paintings_of("a_person_signs_in_with_a_code_shown_here", || {
        let at = SignInAt {
            url: "https://files.example/auth?code=6118-30d3-641a".to_owned(),
            code: "6118-30d3-641a".to_owned(),
        };
        view! {
            <SignInPage
                server={said("https://files.example")}
                at={create_memo(move || Some(at.clone()))}
                back={|| {}}
                on_open={|| {}}
                on_other_server={|| {}}
            />
        }
    });
}

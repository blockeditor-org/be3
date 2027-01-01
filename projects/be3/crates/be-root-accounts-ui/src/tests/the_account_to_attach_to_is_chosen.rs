use super::*;

#[test]
fn the_account_to_attach_to_is_chosen() {
    paintings_of("the_account_to_attach_to_is_chosen", || {
        let account = |name: &str, email: &str| AccountRow {
            key: name.to_owned(),
            name: name.to_owned(),
            email: email.to_owned(),
            server: "be3.example".to_owned(),
            ..AccountRow::default()
        };
        let accounts = vec![account("Ada", "ada@example.com"), account("Work", "")];
        view! {
            <AttachToPage
                from={create_memo(|| "Laptop".to_owned())}
                accounts={create_memo(move || accounts.clone())}
                error={none()}
                back={|| {}}
                on_choose={|_: String| {}}
                on_sign_in={|| {}}
            />
        }
    });
}

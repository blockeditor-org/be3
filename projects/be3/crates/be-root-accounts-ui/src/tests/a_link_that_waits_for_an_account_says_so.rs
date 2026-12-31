use super::*;
use beui_host::native::build;

#[test]
fn a_link_that_waits_for_an_account_says_so() {
    let document = build(|| {
        view! {
            <beui::styled::Root>
                <AccountsScreen
                    accounts={create_memo(Vec::new)}
                    waits={create_memo(|| Some("Choose an account to open the link.".to_owned()))}
                    error={create_memo(|| None)}
                    on_add={|| {}}
                    on_open={|_: String| {}}
                    on_choose_organization={|_: String| {}}
                    on_log_out={|_: String| {}}
                />
            </beui::styled::Root>
        }
    });
    painting_of("a_link_that_waits_for_an_account_says_so", document);
}

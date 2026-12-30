use be_server_portal::{
    Account, IdentityRow, Page, PasskeyOffer, PasskeyStep, Problem, ProviderLink, Screen, Session,
    SessionKind,
};
use beui_paint_snapshot::BrowserSnapshot;

use crate::render;

mod a_page_a_server_sends_suits_a_finger_before_its_scripts_run;
mod a_page_renders_the_same_twice_and_escapes_what_it_shows;
mod a_pages_title_is_a_heading;
mod every_field_is_labelled_by_its_visible_label;
mod forms_escape_their_code_and_leave_validation_to_the_server;
mod the_portal_captures_account_management_and_approval;
mod the_portal_captures_errors_and_server_policy;
mod the_portal_captures_mail_and_completion_pages;
mod the_portal_captures_passkeys;
mod the_portal_captures_signing_in_by_code;
mod the_portal_captures_signing_in_with_providers;
mod the_portal_forms_are_captured_on_desktop_and_phone;
mod the_settings_page_lists_the_last_months_changes;

fn page(screen: Screen) -> Page {
    Page {
        screen,
        csrf: "snapshot-form-token".into(),
        mail_token: "snapshot-mail-token".into(),
        allow_registration: true,
        ..Page::default()
    }
}

fn signed_in(screen: Screen) -> Page {
    Page {
        account: Some(Account {
            display_name: "Alex".into(),
            email: "alex@example.com".into(),
        }),
        email: "alex@example.com".into(),
        display_name: "Alex".into(),
        ..page(screen)
    }
}

/// The page as the server sends it, pointed at by a finger if it is as narrow as a phone's.
fn painting(page: Page, size: [u32; 2]) -> BrowserSnapshot {
    let painting = BrowserSnapshot::new(size, &render(&page));
    match size[0] < 480 {
        true => painting.touched(),
        false => painting,
    }
}

fn dark(page: Page, size: [u32; 2]) -> BrowserSnapshot {
    beui::html::choose_theme(Some(beui::ThemeKind::Dark));
    let snapshot = painting(page, size);
    beui::html::choose_theme(None);
    snapshot
}

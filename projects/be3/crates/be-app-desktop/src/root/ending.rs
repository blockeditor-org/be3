use be_sdk_beui::LiveExt;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{NodeId, Rect};
use be_sdk_beui::desktop::Desktop;
use be_sdk_beui::{EndingAnswer, SessionEnd};
use be_sdk_shell::Workspace;

const CANCEL: &str = "cancel";
const NOW: &str = "now";
const NAMED: usize = 3;

fn title(end: SessionEnd) -> &'static str {
    match end {
        SessionEnd::Close => "Closing the desktop",
        SessionEnd::LogOut => "Logging out",
        SessionEnd::Restart => "Restarting",
        SessionEnd::PowerOff => "Powering off",
    }
}

fn now_label(end: SessionEnd) -> &'static str {
    match end {
        SessionEnd::Close => "Close now",
        SessionEnd::LogOut => "Log out now",
        SessionEnd::Restart => "Restart now",
        SessionEnd::PowerOff => "Power off now",
    }
}

pub(crate) fn said(names: &[String]) -> String {
    let shown: Vec<&str> = names.iter().take(NAMED).map(String::as_str).collect();
    let listed = match (shown.as_slice(), names.len().saturating_sub(NAMED)) {
        ([], _) => return "Every program has closed.".to_owned(),
        ([one], _) => (*one).to_owned(),
        (_, 0) => format!(
            "{} and {}",
            shown[..shown.len() - 1].join(", "),
            shown[shown.len() - 1]
        ),
        (_, more) => format!("{} and {more} more", shown.join(", ")),
    };
    format!("Waiting for {listed} to close.")
}

pub(crate) fn keep_windows_through_ending(workspace: Workspace) {
    let power = Desktop::of(workspace.editor())
        .power()
        .or_default()
        .signal();
    let ending = create_memo(move || power.with(|power| power.ending.is_some()));
    create_effect(move || {
        let ending = ending.get();
        untrack(|| workspace.keep_through_ending(ending));
    });
}

/// Asks whether to go on ending the session while programs are still open, until it can no longer
/// be stopped.
#[component]
pub(crate) fn EndingToast(workspace: Workspace, area: Memo<Rect>) -> NodeId {
    let editor = workspace.editor();
    let power = Desktop::of(editor).power().or_default().signal();
    let ending = create_memo(move || power.with(|power| power.ending.filter(|_| !power.too_late)));
    let names = create_memo(move || workspace.running_names());
    let toasts = create_memo(move || {
        let ending = ending.get()?;
        Some(Toast {
            title: title(ending).to_owned(),
            message: names.with(|names| said(names)),
            actions: vec![
                ToastAction {
                    key: CANCEL.to_owned(),
                    label: "Cancel".to_owned(),
                },
                ToastAction {
                    key: NOW.to_owned(),
                    label: now_label(ending).to_owned(),
                },
            ],
            sticky: true,
            ..Toast::default()
        })
    });
    let answer = move |answer: EndingAnswer| {
        Desktop::of(editor).answer_ending(answer);
    };
    view! {
        <Toasts
            anchor={move || OverlayAnchor::Rect(area.get())}
            edge=Edge::Top
            toasts={move || toasts.get().into_iter().collect::<Vec<_>>()}
            on_action={move |(_, key): (u64, String)| answer(match key == NOW {
                true => EndingAnswer::EndNow,
                false => EndingAnswer::Cancel,
            })}
        />
    }
}

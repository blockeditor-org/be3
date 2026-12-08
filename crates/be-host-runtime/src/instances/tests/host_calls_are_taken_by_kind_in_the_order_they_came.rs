use super::*;

use be_sdk_api::{
    MediaRequest, NotificationReport, NotificationSignal, PlayerCommand, PowerAction,
    ProgramAction, requested,
};

#[test]
fn host_calls_are_taken_by_kind_in_the_order_they_came() {
    crate::run_as_desktop(true);
    let mut instances = placed();
    instances.set_shell(Some(INSTANCE));
    instances.next_screens(PASS);

    let media = [
        MediaRequest::StepVolume(0.05),
        MediaRequest::SetVolume(0.3),
        MediaRequest::Player(PlayerCommand::Next),
    ];
    for request in &media {
        assert!(host_call(
            &mut instances,
            be_sdk_api::desktop::media::__args::MEDIA_REQUEST,
            &be_sdk_api::desktop::media::__args::MediaRequestArgs {
                request: request.clone(),
            },
        ));
    }
    assert!(host_call(
        &mut instances,
        be_sdk_api::desktop::power::__args::POWER_REQUEST,
        &be_sdk_api::desktop::power::__args::PowerRequestArgs {
            action: PowerAction::Suspend,
        },
    ));
    let notification = NotificationReport {
        received: Some(3),
        signals: vec![NotificationSignal::ActionInvoked {
            id: 2,
            key: "default".to_owned(),
        }],
        kept: vec![2],
    };
    assert!(host_call(
        &mut instances,
        be_sdk_api::desktop::notifications::__args::NOTIFICATIONS_REPORT,
        &be_sdk_api::desktop::notifications::__args::NotificationsReportArgs {
            report: notification.clone(),
        },
    ));
    let close = ProgramAction::List { icon_size: 4 };
    assert!(host_call(
        &mut instances,
        be_sdk_api::desktop::programs::__args::PROGRAMS_REQUEST,
        &be_sdk_api::desktop::programs::__args::ProgramsRequestArgs {
            action: close.clone(),
        },
    ));

    assert_eq!(
        take(&mut instances, requested::media),
        media.to_vec(),
        "each kind of call is taken by its own reader, in the order it was made"
    );
    assert!(take(&mut instances, requested::media).is_empty());
    assert_eq!(
        take(&mut instances, requested::power),
        vec![PowerAction::Suspend]
    );
    assert_eq!(
        take(&mut instances, requested::notification_report),
        vec![notification]
    );
    assert_eq!(take(&mut instances, requested::program), vec![close]);

    while host_call(
        &mut instances,
        be_sdk_api::desktop::media::__args::MEDIA_REQUEST,
        &be_sdk_api::desktop::media::__args::MediaRequestArgs {
            request: MediaRequest::ToggleMute.clone(),
        },
    ) {}
    let focus = ProgramAction::List { icon_size: 8 };
    assert!(
        host_call(
            &mut instances,
            be_sdk_api::desktop::programs::__args::PROGRAMS_REQUEST,
            &be_sdk_api::desktop::programs::__args::ProgramsRequestArgs {
                action: focus.clone(),
            },
        ),
        "a full queue of one kind of call leaves room for the others"
    );
    assert_eq!(take(&mut instances, requested::program), vec![focus]);
    assert_eq!(
        take(&mut instances, requested::media).len(),
        crate::published::MAX_CALLS,
        "calls nobody takes are held only up to a limit"
    );
}

fn take<C>(
    instances: &mut Instances,
    accept: impl Fn(&be_sdk_api::ops::Started) -> Option<C>,
) -> Vec<C> {
    let mut taken = Vec::new();
    instances.take_calls(&mut |called| match accept(called) {
        Some(call) => {
            taken.push(call);
            true
        }
        None => false,
    });
    taken
}

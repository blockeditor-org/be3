impl crate::shell_types::EditorEvent {
    /// Adds `event` to the `events` an editor has yet to take. Of a kind where only the latest
    /// matters (the place revealed, the settings an artifact is made again with) the one waiting
    /// goes, and any other is kept once, at its latest place; only what a host channel carried is
    /// never replaced. The stack keeps a channel's news back while any
    /// waits here.
    pub fn queue(events: &mut Vec<Self>, event: Self) {
        events.retain(|waiting| match (waiting, &event) {
            (Self::Reveal(_), Self::Reveal(_))
            | (Self::RegenerateArtifact(_), Self::RegenerateArtifact(_)) => false,
            (Self::Member(_) | Self::Channel(_), _) => true,
            (waiting, event) => waiting != event,
        });
        events.push(event);
    }
}

impl crate::blocks::ShowRequest {
    pub fn queue(requests: &mut Vec<Self>, request: Self) {
        requests.retain(|waiting| *waiting != request);
        requests.push(request);
    }
}

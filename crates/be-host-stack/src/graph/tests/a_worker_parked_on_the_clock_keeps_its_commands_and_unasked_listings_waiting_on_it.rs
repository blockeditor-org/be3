use super::*;

/// What `settle` hears of `graph` with `pending` commands, the one running `parked` on the
/// clock or not.
fn busy(graph: &Graph, pending: usize, parked: bool) -> Vec<String> {
    let seen = crate::seen::Seen {
        graph: crate::Part::new(graph.clone()),
        connected: true,
        ..Default::default()
    };
    seen.busy_with(false, pending, parked, None)
}

/// While the command running waits on the clock (a replica's open waiting out `EARLY_OPEN`),
/// the commands behind it and the listings the worker has yet to ask for between them wait on
/// the clock too: they keep no driver waiting. A listing already asked for, which waits on the
/// server, still does.
#[test]
fn a_worker_parked_on_the_clock_keeps_its_commands_and_unasked_listings_waiting_on_it() {
    let block = Uuid::from_u128(1);
    let mut graph = Graph::default();
    graph.want(Owner::Host, vec![Query::Backrefs(block)]);
    assert_eq!(
        busy(&graph, 2, false),
        [
            "the block store has commands to carry out",
            "the block store loads the organization's graph"
        ]
    );
    assert!(busy(&graph, 2, true).is_empty(), "both wait on the clock");

    assert_eq!(graph.take_wanted(), vec![Listing::Backrefs(block)]);
    assert_eq!(
        busy(&graph, 2, true),
        ["the block store loads the organization's graph"],
        "asked for, it waits on the server"
    );
}

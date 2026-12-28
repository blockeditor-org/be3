use super::*;

#[test]
fn a_listing_whose_request_got_no_answer_is_asked_for_again() {
    let folder = Uuid::from_u128(1);
    let mut graph = Graph::default();
    graph.want(Owner::Host, vec![Query::Children(folder)]);
    let asked = graph.take_wanted();
    assert!(!asked.is_empty());
    assert!(graph.fetching(), "what was asked for is being fetched");

    // The connection closed under the request: nothing was answered, so nothing failed.
    for listing in &asked {
        graph.unfetch(*listing);
    }
    assert_eq!(graph.failed_listings(), 0);
    assert_eq!(graph.take_wanted().len(), asked.len(), "asked for again");

    // What the server did answer, with an error, is failed until it is asked again.
    for listing in &asked {
        graph.failed(*listing, "no".to_owned(), true);
        graph.unfetch(*listing);
    }
    assert_eq!(graph.failed_listings(), asked.len());
    assert!(graph.take_wanted().is_empty());

    // Asked again by itself it goes on saying so, where a person who asks sees it load.
    assert!(graph.asks_again());
    for (afresh, failed) in [(false, true), (true, false)] {
        graph.ask_again(afresh);
        assert_eq!(graph.take_wanted().len(), asked.len());
        assert_eq!(graph.failure(Query::Children(folder)).is_some(), failed);
        for listing in &asked {
            graph.failed(*listing, "no".to_owned(), true);
        }
        assert!(graph.failure(Query::Children(folder)).is_some());
    }

    // What it refuses for good is asked again only by the person.
    graph.ask_again(true);
    for listing in graph.take_wanted() {
        graph.failed(listing, "never".to_owned(), false);
    }
    assert!(!graph.asks_again());
    graph.ask_again(false);
    assert!(graph.take_wanted().is_empty());
    graph.ask_again(true);
    assert_eq!(graph.take_wanted().len(), asked.len());
}

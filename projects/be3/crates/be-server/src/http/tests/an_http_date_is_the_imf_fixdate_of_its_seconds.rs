use super::*;

/// The Date header the server stamps its responses with names the day, the date and the time
/// as RFC 9110's IMF-fixdate does, across a leap day and before the epoch.
#[test]
fn an_http_date_is_the_imf_fixdate_of_its_seconds() {
    assert_eq!(http_date(0), "Thu, 01 Jan 1970 00:00:00 GMT");
    assert_eq!(http_date(784_111_777), "Sun, 06 Nov 1994 08:49:37 GMT");
    assert_eq!(http_date(951_782_400), "Tue, 29 Feb 2000 00:00:00 GMT");
    assert_eq!(http_date(-1), "Wed, 31 Dec 1969 23:59:59 GMT");
}

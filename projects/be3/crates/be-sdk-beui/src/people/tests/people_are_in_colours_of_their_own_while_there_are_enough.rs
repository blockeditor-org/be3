use super::*;

fn names(present: &[u64]) -> Vec<(u64, &'static str)> {
    let people = colored(present.to_vec()).into_iter();
    people
        .map(|person| (person.client, person.color_name))
        .collect()
}

#[test]
fn people_are_in_colours_of_their_own_while_there_are_enough() {
    assert_eq!(names(&[17, 9]), [(9, "orange"), (17, "yellow")]);
    assert_eq!(
        names(&[9]),
        [(9, "orange")],
        "no other's going changes theirs"
    );
    assert_eq!(
        names(&[9, 17, 18]),
        [(9, "orange"), (17, "yellow"), (18, "green")]
    );

    let many = names(&(0..10).map(|client| client * 8).collect::<Vec<_>>());
    for (name, _) in COLORS {
        let shared = many.iter().filter(|(_, held)| *held == name).count();
        assert!((1..=2).contains(&shared), "{name} is {shared} people's");
    }
}

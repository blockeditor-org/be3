use super::*;

#[test]
fn room_the_guest_misplaces_traps() {
    for (at, why) in [(33, "misaligned"), (252, "past the end")] {
        let mut guest = Fake::new(256);
        guest.places = Some(at);
        let mut result = Lowering::new(8, 4);
        result.list(0, 0, 2, 4, 4).unwrap();
        result.give(&mut guest, 0).unwrap();
        let owed = guest.owed.take().unwrap();
        assert!(owed.pay(&mut guest).is_err(), "{why}");
        assert_eq!(guest.memory, vec![0; 256], "nothing is written");
    }
}

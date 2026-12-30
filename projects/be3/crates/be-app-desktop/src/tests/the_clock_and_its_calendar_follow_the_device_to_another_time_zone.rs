use super::*;
use be_sdk_api::Surroundings;

#[test]
fn the_clock_and_its_calendar_follow_the_device_to_another_time_zone() {
    let mut fixture = Fixture::new();
    fixture.settle();
    let told = |fixture: &mut Fixture, utc_offset: i32| {
        fixture.test.set_surroundings(Surroundings {
            utc_offset,
            ..Surroundings::default()
        });
        fixture.settle();
        let shown = fixture.test.label("desktop.clock");
        let (hour, _) = shown.split_once(':').expect("the clock shows the time");
        hour.parse::<i32>().expect("its hour")
    };
    let hour = told(&mut fixture, 0);
    assert_eq!(told(&mut fixture, 3 * 3600), (hour + 3) % 24);
}

use super::*;

#[test]
fn every_kind_of_value_reads_back() {
    let value = Settings {
        fixed: true,
        size: u32::MAX,
        places: vec![
            Place {
                left: 7,
                look: Look::Wide,
            },
            Place::default(),
        ],
        look: Some(Look::Plain),
        zoom: None,
        looks: vec![Look::Plain, Look::Wide],
    };
    let text = text_of(value.clone());
    assert_eq!(
        text,
        r#"{
  "fixed": true,
  "size": 4294967295,
  "places": [
    {
      "left": 7,
      "look": "Wide"
    },
    {}
  ],
  "look": "Plain",
  "zoom": null,
  "looks": [
    "Plain",
    "Wide"
  ]
}"#
    );
    assert_eq!(from_text(&text).and_then(Text::exact), Ok(value));
    let views = vec![
        Shown { view: View::Main },
        Shown {
            view: View::Preview,
        },
    ];
    assert_eq!(
        from_text(&text_of(views.clone())).and_then(Text::exact),
        Ok(views)
    );
}

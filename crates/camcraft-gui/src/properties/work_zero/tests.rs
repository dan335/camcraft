//! The work zero's words under its box picker.

use super::*;

/// A zero on the stock's bottom is on the bed, and the words say to touch
/// off there, not on the top; one on its top says the other way round.
#[test]
fn the_words_say_where_to_touch_off() {
    let bed = box_zero_words(BoxOf::Stock, Along::Min, Along::Min, Along::Min);
    assert_eq!(
        bed,
        "The work zero is at the bottom, front-left corner of the stock. That is on the bed, so \
         touch the tool off on the bed, not on the stock's top."
    );
    let top = box_zero_words(BoxOf::Stock, Along::Min, Along::Min, Along::Max);
    assert!(
        top.ends_with("Touch the tool off on the stock's top, not on the bed."),
        "{top}"
    );
    let models = box_zero_words(BoxOf::Model, Along::Center, Along::Center, Along::Min);
    assert!(
        models.starts_with("The work zero is at the centre of the bottom of the models' box."),
        "{models}"
    );
}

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

/// A setup set on dowel pins tells the operator to set the block on the
/// pins, keep the X and Y zero the setup that bored the holes left, copied
/// across where the two are cut on different work offsets, and touch off
/// only Z; never to touch off X or Y on the block. The setup that bores the
/// holes says to leave the spoilboard in place (decision 0125).
#[test]
fn a_setup_on_pins_is_told_to_touch_off_only_z() {
    let top = Origin::BoxPoint {
        of: BoxOf::Stock,
        x: Along::Min,
        y: Along::Min,
        z: Along::Max,
        offset: [0.0; 3],
    };
    assert_eq!(
        pinned_words(&top, "top", Some((55, 54))),
        "Set the block on the two pins. Keep the X and Y zero that 'top' set on G54. This setup \
         is cut on G55, so copy X and Y from G54 to G55. Do not touch off X or Y on the block. \
         Touch off only Z, on the stock's top."
    );
    let same = pinned_words(&top, "top", Some((54, 54)));
    assert!(
        same.contains("Keep the X and Y zero that 'top' set on G54. Do not touch"),
        "{same}"
    );
    assert!(!same.contains("copy"), "{same}");
    let unknown = pinned_words(&Origin::default(), "top", None);
    assert!(
        unknown.contains("Keep the X and Y zero that 'top' set. "),
        "{unknown}"
    );
    assert!(!unknown.contains("corner"), "{unknown}");
    assert_eq!(
        bores_words("bottom"),
        "This setup bores the pin holes for 'bottom' through the stock and into the spoilboard. \
         Leave the spoilboard in place until 'bottom' is cut."
    );
}

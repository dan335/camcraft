use super::*;

/// Against the grain at full strength, conventional takes all of the
/// slowing, across two thirds and climbing a third; with it or neither,
/// none.
#[test]
fn the_travel_weighs_the_slowing() {
    let against = |t| weight(Meeting::new(Band::Against, t, 1.0));
    assert_eq!(against(Travel::Conventional), 1.0);
    assert!((against(Travel::Across) - 2.0 / 3.0).abs() < 1e-12);
    assert!((against(Travel::Climbing) - 1.0 / 3.0).abs() < 1e-12);
    for band in [Band::With, Band::Neutral] {
        assert_eq!(weight(Meeting::new(band, Travel::Conventional, 1.0)), 0.0);
    }
    // Half as strong, half the slowing.
    let half = weight(Meeting::new(Band::Against, Travel::Conventional, 0.5));
    assert!((half - 0.5).abs() < 0.01, "{half}");
}

/// Runs of samples that ask the same feed are one piece; a piece shorter
/// than the shortest goes into its slower neighbour at the slower feed, so
/// nothing is eased less than asked.
#[test]
fn short_pieces_go_into_the_slower_neighbour() {
    let wanted = [
        1000.0, 1000.0, 1000.0, 800.0, 1000.0, 1000.0, 600.0, 600.0, 600.0,
    ];
    // Each sample a tenth of a millimetre: the lone 800 is short.
    let found = pieces(&wanted, 0.1, 0.15);
    assert_eq!(found, vec![(0, 4, 800.0), (4, 6, 1000.0), (6, 9, 600.0)]);
    // A longer shortest takes the two-sample piece too, into the 600.
    let found = pieces(&wanted, 0.1, 0.25);
    assert_eq!(found, vec![(0, 4, 800.0), (4, 9, 600.0)]);
    // One piece stays one, however short.
    assert_eq!(pieces(&[700.0], 0.1, 5.0), vec![(0, 1, 700.0)]);
}

/// Neighbours at one feed are made one.
#[test]
fn pieces_at_one_feed_are_joined() {
    let joined = joined(vec![(0, 2, 900.0), (2, 5, 900.0), (5, 6, 1000.0)]);
    assert_eq!(joined, vec![(0, 5, 900.0), (5, 6, 1000.0)]);
}

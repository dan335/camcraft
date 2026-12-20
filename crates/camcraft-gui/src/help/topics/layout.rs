//! A layout's panel: the tabs that hold its parts to the stock round them
//! ([decision 0120]).
//!
//! [decision 0120]: ../../../../../docs/decisions/0120-tabs-on-the-layout.md

use crate::help::Figure;
use crate::help::figures::Tab;

topics! {
    TABS: "Tabs",
        "Leaves bridges of stock from each model to the stock round it, so a part cut free stays held. Every operation of every setup holding this layout leaves them.",
        Figure::Tab(Tab::All);
    TAB_SHAPE: "Shape",
        "Rectangular tabs are square-sided. Triangular ones are ramped over, so the tool never plunges.",
        Figure::Tab(Tab::Shape);
    TAB_WIDTH: "Width",
        "How wide each tab is along the model's outline, at its top.",
        Figure::Tab(Tab::Width);
    TAB_HEIGHT: "Height",
        "How high each tab is, from the lowest stock left where it stands: the stock's bottom, or what cuts from the other side left.",
        Figure::Tab(Tab::Height);
    TAB_SPACING: "Spacing",
        "About how far apart tabs are round each outline. There are always at least two to an outline.",
        Figure::Tab(Tab::Spacing);
    TAB_OPENINGS: "Openings",
        "Puts tabs round the holes and windows through a model too, to hold what is cut out of them. Leave it off when the holes are drilled or bored.";
}

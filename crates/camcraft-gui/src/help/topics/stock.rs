//! A stock's panel: its shape, and its size and place round the models; for
//! a sheet, how it lays its parts out.

use crate::help::Figure;
use crate::help::figures::{Gap, Margin, Packing};

topics! {
    SHAPE: "Shape",
        "Around models grows a box round the models by margins. A fixed box is a size you give, placed against them. A sheet is a board of a size you give, its models arranged on it to fit.";
    SHEET_SIZE: "Size",
        "The sheet's length along X, width along Y and thickness, as bought.";
    CORNER: "Corner",
        "Where the sheet's front-left bottom corner is, whatever its models.";
    SPACING: "Spacing",
        "The least gap between two models, seen from above. Leave at least the cutter's width to cut between them.",
        Figure::SheetGap(Gap::Spacing);
    BORDER: "Border",
        "The least gap between a model and the sheet's edge, seen from above.",
        Figure::SheetGap(Gap::Border);
    ROTATION: "Rotation",
        "The turns about Z a model may be given to fit. None keeps every model turned as it is, for grain that must run one way.";
    STEP: "Step",
        "A model may be turned by any whole number of this many degrees.";
    FROM: "Pack from",
        "The corner the first models go in, seen from above: the front is towards −Y, the left towards −X.",
        Figure::Packing(Packing::From);
    ALONG: "Along",
        "The direction the sheet is used up in: models fill across it first, so an offcut is left whole at the far end.",
        Figure::Packing(Packing::Along);
    SEAT: "Seat",
        "Bottom sets each model on the sheet's bottom face, to be cut out of it. Top puts its highest point level with the sheet's top.";
    PARTS: "Models",
        "The models arranged on this sheet. The sheet puts each where it fits, so a model on it cannot be moved by hand. A model can be on one sheet of a layout only.";
    COPIES: "Copies",
        "How many of this model to fit on the sheet. What is picked on one copy is picked on every copy. Copies with no room are left out; the rest are cut.";
    GRAIN: "Grain",
        "The turns this model may take instead of the sheet's. None, or a half turn, keeps its grain running the way the model is drawn.";
    GRAIN_STEP: "Grain step",
        "This model's copies may be turned by any whole number of this many degrees.";
    SIZE: "Size",
        "How long the block is along each axis.";
    POSITION: "Position",
        "Where the block sits along each axis: centred on the models, past one side of them, or at a coordinate.";
    OFFSET: "Offset",
        "How far the block's side is past the models', or the coordinate its low side is at.";
    MARGIN_X: "X margin",
        "Material beyond the models on each side along X.",
        Figure::Margin(Margin::X);
    MARGIN_Y: "Y margin",
        "Material beyond the models on each side along Y.",
        Figure::Margin(Margin::Y);
    MARGIN_TOP: "Top margin",
        "Material above the models' top, for facing off.",
        Figure::Margin(Margin::Top);
    MARGIN_UNDER: "Margin underneath",
        "Material below the models' bottom, so cutting through leaves a clean edge.",
        Figure::Margin(Margin::Under);
    MATERIAL: "Material",
        "What the block is made of. The kind is enough: a run's chips are held to a chart for it. Not said, hardwood's is used, and the run says so.";
    KIND: "Kind",
        "A wood, a board, a plastic or a metal: it picks the chart of the chips a tool wants. Soft plastics have none, so their chips are not measured.";
    GRADE: "Grade",
        "The steel as bought: mild, alloy annealed or pre-hardened, or tool steel annealed. It picks the steel's figures. Not said, mild is taken.";
    WOOD: "Wood",
        "The species, if it is on the list, or its density typed in. The force a cut takes follows the wood's density; the chips do not need it.";
    DENSITY: "Density",
        "How heavy the material is, in kilograms a cubic metre, dried for use indoors: hard maple is about 700, the pines on the list 390 to 570.";
    GRAIN_RUNS: "Grain",
        "Which way the fibres run along the block's top. A run reading the chips notes walls cut against it, where tear-out is likely. The view draws it on the block.";
    GRAIN_ANGLE: "Grain angle",
        "The grain's angle from X towards Y, seen from above, in degrees.";
}

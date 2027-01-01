//! A stock's panel: its shape, and its size and place round the models; for
//! a sheet, how it lays its parts out.

use crate::help::Figure;
use crate::help::figures::{Gap, Margin, Packing};

topics! {
    SHAPE: "Shape",
        "Around models is a box that grows round the models by margins. Fixed box is a size you give. Sheet is a board you size, with the models arranged on it.";
    SHEET_SIZE: "Size",
        "The sheet's length along X, its width along Y and its thickness, as you bought it.";
    CORNER: "Corner",
        "Where the sheet's front-left bottom corner is. It stays there whatever models are on the sheet.";
    SPACING: "Spacing",
        "The smallest gap between two models, seen from above. Leave at least the cutter's width, so it can cut between them.",
        Figure::SheetGap(Gap::Spacing);
    BORDER: "Border",
        "The smallest gap between a model and the sheet's edge, seen from above.",
        Figure::SheetGap(Gap::Border);
    ROTATION: "Rotation",
        "How far a model may be turned about Z to fit. None keeps every model turned as it is, for grain that must run one way.";
    STEP: "Step",
        "A model may be turned by any whole number of this many degrees.";
    FROM: "Pack from",
        "The corner the first models go in, seen from above. The front is towards −Y, and the left is towards −X.",
        Figure::Packing(Packing::From);
    ALONG: "Along",
        "The direction the sheet is used up in. Models fill across it first, so the offcut is left whole at the far end.",
        Figure::Packing(Packing::Along);
    SEAT: "Seat",
        "Bottom sets each model on the sheet's bottom face, to be cut out of it. Top puts the model's highest point level with the sheet's top.";
    PARTS: "Models",
        "The models arranged on this sheet. The sheet puts each one where it fits, so you can't move a model on it by hand. A model can be on only one sheet of a layout.";
    COPIES: "Copies",
        "How many of this model to fit on the sheet. What you pick on one copy is picked on every copy. Copies with no room are left out, and the rest are cut.";
    GRAIN: "Grain",
        "How far this model may be turned instead of the sheet's setting. None, or a half turn, keeps its grain running the way the model is drawn.";
    GRAIN_STEP: "Grain step",
        "This model's copies may be turned by any whole number of this many degrees.";
    SIZE: "Size",
        "How long the block is along each axis.";
    POSITION: "Position",
        "Where the block sits along each axis: centered on the models, past one side of them, or at a coordinate.";
    OFFSET: "Offset",
        "How far the block's side is past the models' side, or the coordinate of its low side.";
    MARGIN_X: "X margin",
        "Extra stock beyond the models on each side along X.",
        Figure::Margin(Margin::X);
    MARGIN_Y: "Y margin",
        "Extra stock beyond the models on each side along Y.",
        Figure::Margin(Margin::Y);
    MARGIN_TOP: "Top margin",
        "Extra stock above the models' top, to face off.",
        Figure::Margin(Margin::Top);
    MARGIN_UNDER: "Margin underneath",
        "Extra stock below the models' bottom, so cutting through leaves a clean edge.",
        Figure::Margin(Margin::Under);
    MATERIAL: "Material",
        "What the stock is made of. The type is enough, because a run checks the chips against a chart for it. If it is not set, hardwood is used, and the run tells you.";
    KIND: "Type",
        "A wood, a board, a plastic or a metal. It picks the chart of the chips a tool wants. Soft plastics have no chart, so their chips are not measured.";
    GRADE: "Grade",
        "The steel as you bought it: mild, alloy annealed or pre-hardened, or tool steel annealed. It picks the steel's cutting data. If it is not set, mild is used.";
    WOOD: "Wood",
        "The species if it is on the list, or else its density typed in. The force a cut takes depends on the wood's density. The chips do not need it.";
    DENSITY: "Density",
        "How heavy the material is, in kilograms per cubic metre, dried for indoor use. Hard maple is about 700, and the pines on the list are 390 to 570.";
    GRAIN_RUNS: "Grain",
        "Which way the wood fibres run along the stock's top. A run notes walls cut against the grain, where tear-out is likely. The view draws the grain on the stock.";
    GRAIN_ANGLE: "Grain angle",
        "The grain's angle from X towards Y, seen from above, in degrees.";
}

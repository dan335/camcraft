//! A model's panel and a part's: a model's shape and units, and where a
//! part stands in its layout (a model fixture's position and rotation too).

topics! {
    BOX_SIZE: "Size",
        "The box's length along X, Y and Z. Its corner of least X, Y and Z is at its zero. Select the box in a layout to move it there.";
    DIAMETER: "Diameter",
        "How wide the shape is across. A round shape stands on its zero, with its middle on the Z axis.";
    OUTER: "Outer diameter",
        "How wide the tube is across its outside.";
    INNER: "Inner diameter",
        "How wide the hole down the middle of the tube is. It must be less than the outer diameter.";
    BOTTOM: "Bottom diameter",
        "How wide the cone is across at its foot.";
    TOP: "Top diameter",
        "How wide the cone is across at its top. 0 makes a point. It cannot be wider than the bottom: for that, turn the cone over with the model's rotation.";
    HEIGHT: "Height",
        "How high the shape stands. A wedge is this high at its zero and slopes down to nothing at its far end.";
    LENGTH: "Length",
        "How long the wedge is along X. Its top slopes down along this length. Its corner of least X, Y and Z is at its zero.";
    WIDTH: "Width",
        "How wide the wedge is along Y.";
    UNITS: "Units",
        "The unit an STL's numbers are in. An STL file does not record its unit, so check it before you cut.";
    POSITION: "Position",
        "Moves the model along X, Y and Z. In a layout, it is measured from the layout's zero, the small grey cross in the view. A model fixture is measured on the bed.";
    ROTATION: "Rotation",
        "Turns the model about X, then Y, then Z. It turns in its layout, or on the bed for a model fixture.";
    SCALE: "Scale",
        "Grows or shrinks the model. 1× is the size in its file.";
    UNIFORM: "Uniform",
        "Keeps the scale the same along X, Y and Z.";
    MODEL_ROTATION: "Rotation",
        "Turns the model about its file's zero, about X, then Y, then Z. Use it for a file drawn the wrong way up. Every layout that uses the model sees it turned.";
    MODEL_FACE_UP: "Face up",
        "Click a flat face of the model in the view to turn it up. This sets the model's rotation, so every layout that uses the model sees it turned. Esc stops.";
    MODEL_FACE_DOWN: "Face down",
        "Click a flat face of the model in the view to turn it face down. This sets the model's rotation, so every layout that uses the model sees it turned. Esc stops.";
    QUARTER_TURN: "Quarter turn",
        "Turns the model 90° more about X, Y or Z, as it now stands. Four turns about one axis bring it back.";
    MODEL_SCALE: "Scale",
        "Grows or shrinks the model the same every way. Use it for a file drawn at the wrong size. 1× is the size in its file. Every layout sees it scaled.";
    PART: "Part",
        "Which part of its file this model is, counted in the file's order. The rest of the file is left out.";
    ACROSS: "Copies across",
        "How many copies of this model stand in a row along X. Each copy is cut the same way. What you pick on one copy is picked on every copy.";
    DOWN: "Copies down",
        "How many rows of copies stand along Y. Each row has as many copies as the first.";
    GAP: "Gap",
        "The space between one copy and the next, along X and along Y. A gap of 0 leaves the copies touching.";
    FACE_UP: "Face up",
        "Click a flat face in the view to turn it up. The model's middle keeps its X and Y, and its lowest point keeps its height. Esc stops.";
    FACE_DOWN: "Face down",
        "Click a flat face in the view to turn it down onto the table. The model's middle keeps its X and Y, and its lowest point keeps its height.";
    ADD_PART: "Add model",
        "Puts a model already in the job into this layout, where its file has it. Select it to move it. A model can be in several layouts, placed differently in each.";
    SIZE: "Size",
        "Its length along X, Y and Z, as the job reads its file. A layout that turns it changes how it lies there, not this.";
    KIND: "Type",
        "What its file holds: an exact shape from a STEP file, cut to its true curves, or a mesh of flat triangles from an STL file.";
    READ_AS: "Read as",
        "The unit its file's numbers were read in, and why: the file records it, you chose it here, or millimetres because the file does not record one.";
    BODIES: "Bodies",
        "How many separate solids its file holds. Split into its parts, below, makes a model of each.";
    VOLUME: "Volume",
        "How much space the model fills, added up from its triangles. It is a little under the true volume where the model curves. It shows only for a closed shape.";
    ORIGIN: "Origin",
        "The point of the model that a layout places. A layout's position puts this point where it says, and a layout's rotation turns the model about it. At first it is the zero in the model's file. Choose a point of its box, or pick a corner on it, to use that point instead. ↺ goes back to the file's zero.";
    ORIGIN_ON_BOX: "On its box",
        "Click a point of the box round the model, seen from above, and choose its height. That point becomes the model's origin. It stays that point of the box when you turn the model.";
    ORIGIN_PICKED: "On the model",
        "Click a corner of the model in the view to make it the model's origin. The origin stays on that corner when you turn or scale the model. Esc stops.";
    LAYOUTS: "Layouts",
        "The layouts this model is in. To add it to another layout, use that layout's Models row in the tree.";
    SETUPS: "Setups",
        "The setups that cut this model, because they cut a layout it is in.";
    WALL_CORNER: "Tightest wall corner",
        "The smallest radius where two walls meet inside the model. A tool of a larger radius cannot cut that corner fully. \"About\" means it is estimated.";
    SHARP_CORNERS: "Sharp wall corners",
        "How many corners between two walls have no rounding. A round tool cannot cut them square.";
    FLOOR_CORNERS: "Floor corners",
        "How walls meet the floor. A sharp corner needs a flat end to cut it square. A rounded one fits a round end of that radius or less.";
    HOLLOW_CURVE: "Tightest hollow curve",
        "A curved surface that is not a corner, such as a bowl's side. A round end of up to this radius fits it.";
    HOLES: "Smallest hole",
        "The smallest round hole, how many holes there are, and whether they go through. A hole is not counted as a corner.";
    POCKET: "Deepest pocket",
        "Where water poured from above would stand deepest. Its depth runs down from where it would overflow. Its width is the widest circle that fits.";
    LOWEST: "Lowest point",
        "How far the lowest point seen from above is below the top. It says how far a tool must reach.";
    NOTHING: "Nothing to measure",
        "The model has no faces, so it has no corners, holes or pockets to measure.";
    SPLIT: "Split into its parts",
        "Makes a model of each part in its file, in this model's place wherever it is used. Faces picked on it go to their part.";
}

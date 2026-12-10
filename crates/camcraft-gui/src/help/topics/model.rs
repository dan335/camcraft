//! A model's panel and a part's: a model's shape and units, and where a
//! part stands in its layout (a model fixture's position and rotation too).

topics! {
    BOX_SIZE: "Size",
        "A box's length along X, Y and Z, its corner of least X, Y and Z at its own origin. Each layout it is a part of says where it stands.";
    UNITS: "Units",
        "What an STL's numbers are in. An STL does not say, so check before cutting.";
    POSITION: "Position",
        "Moves it along X, Y and Z: a part in its layout, a model fixture on the bed.";
    ROTATION: "Rotation",
        "Turns it about X, then Y, then Z: a part in its layout, a model fixture on the bed.";
    SCALE: "Scale",
        "Grows or shrinks the model. 1× is the size in its file.";
    UNIFORM: "Uniform",
        "Keeps the scale the same along X, Y and Z.";
    PART: "Part",
        "Which part of its file this model is, counted in the file's order. The rest of the file is left out.";
    FACE_UP: "Face up",
        "Click a flat face in the view to turn it up. The part's middle keeps its X and Y and its lowest point its height. Esc stops.";
    FACE_DOWN: "Face down",
        "Click a flat face in the view to turn it down, onto the table. The part's middle keeps its X and Y and its lowest point its height.";
    ADD_PART: "Add part",
        "Makes a model already in the job a part of this layout, where its file puts it. A model may be a part of several layouts, placed differently in each.";
    SPLIT: "Split into its parts",
        "Makes a model of each part its file holds, in its place wherever this one is used. Faces picked on it go to their part.";
}

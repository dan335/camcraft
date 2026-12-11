//! A model's panel and a part's: a model's shape and units, and where a
//! part stands in its layout (a model fixture's position and rotation too).

topics! {
    BOX_SIZE: "Size",
        "A box's length along X, Y and Z, its corner of least X, Y and Z at its own origin. Select it in a layout to move it there.";
    UNITS: "Units",
        "What an STL's numbers are in. An STL does not say, so check before cutting.";
    POSITION: "Position",
        "Moves it along X, Y and Z. In a layout, it is measured from the layout's zero, the small grey cross in the view; a model fixture, on the bed.";
    ROTATION: "Rotation",
        "Turns it about X, then Y, then Z: in its layout, or on the bed for a model fixture.";
    SCALE: "Scale",
        "Grows or shrinks the model. 1× is the size in its file.";
    UNIFORM: "Uniform",
        "Keeps the scale the same along X, Y and Z.";
    PART: "Part",
        "Which part of its file this model is, counted in the file's order. The rest of the file is left out.";
    FACE_UP: "Face up",
        "Click a flat face in the view to turn it up. The model's middle keeps its X and Y and its lowest point its height. Esc stops.";
    FACE_DOWN: "Face down",
        "Click a flat face in the view to turn it down, onto the table. The model's middle keeps its X and Y and its lowest point its height.";
    ADD_PART: "Add model",
        "Puts a model already in the job into this layout, where its file has it. Select it to move it. A model can be in several layouts, placed differently in each.";
    SIZE: "Size",
        "Its length along X, Y and Z, as the job reads its file. A layout that turns it changes how it lies there, not this.";
    KIND: "Kind",
        "What its file holds: an exact shape from a STEP file, cut to its true curves, or a mesh of flat triangles from an STL file.";
    READ_AS: "Read as",
        "What its file's numbers were taken to be, and why: said by the file, chosen here, or taken as millimetres where nothing said.";
    BODIES: "Bodies",
        "How many separate solids its file holds. Split into its parts, below, makes a model of each.";
    VOLUME: "Volume",
        "How much space it fills, added up from its triangles: a little under the true figure where it curves. Shown for a closed shape only.";
    ORIGIN: "Origin",
        "Where its file's zero is on it. A layout places a model by that point, so this says why it lands where it does.";
    LAYOUTS: "Layouts",
        "The layouts it is arranged in. A layout's Models row in the tree adds it to another.";
    SETUPS: "Setups",
        "The setups that cut it: those that cut a layout it is in.";
    SPLIT: "Split into its parts",
        "Makes a model of each part its file holds, in its place wherever this one is used. Faces picked on it go to their part.";
}

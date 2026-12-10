//! A model's panel: its units and where it sits in the job.

topics! {
    BOX_SIZE: "Size",
        "A box's length along X, Y and Z, its corner of least X, Y and Z at the job's origin before it is moved.";
    UNITS: "Units",
        "What an STL's numbers are in. An STL does not say, so check before cutting.";
    POSITION: "Position",
        "Moves the model in the job along X, Y and Z.";
    ROTATION: "Rotation",
        "Turns the model about the job's X, then Y, then Z.";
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
    ADD_PART: "Add part",
        "Makes a model already in the job a part of this layout, where its file puts it. A model may be a part of several layouts, placed differently in each.";
    SPLIT: "Split into its parts",
        "Makes a model of each part its file holds, in its place wherever this one is used. Faces picked on it go to their part.";
}

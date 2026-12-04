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
}

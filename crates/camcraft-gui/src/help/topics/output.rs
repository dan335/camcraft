//! An NC program's panel: what is a machine's, its post, the machine, where
//! its programs go and how they are named, and the setups it writes.

topics! {
    POST: "Post",
        "The controller the programs are written for. File… loads a machine profile of your own.";
    MACHINE: "Machine",
        "The machine its setups are cut on: one the job has, or a copy from your library or the System ones. Its nose is checked for a tool with no holder.";
    FOLDER: "Folder",
        "Where its programs are written: beside the job file unless Choose… puts them elsewhere.";
    FILES: "Programs",
        "One file for each setup, every operation in it with the tools changed inside it, or one file for each operation.";
    AUTO: "Post automatically",
        "Writes its programs once every setup it writes is generated and passes its checks. Never where a check failed.";
    WCS: "Work offset",
        "Which of the machine's work offsets the setup is cut at. Touch off into the same one.";
    FILE: "File name",
        "What the setup's programs are named after: letters, digits, - and _. Left empty, the setup's own name.";
    OPERATIONS: "Operations",
        "Which of the setup's operations it writes. All takes those added later too.";
}

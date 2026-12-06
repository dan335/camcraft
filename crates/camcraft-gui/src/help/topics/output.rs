//! An NC program's panel: what is a machine's, its post, the machine, where
//! its programs go and how they are named, and the setups it writes.

topics! {
    MACHINE: "Machine",
        "The machine its setups are cut on, from the job, your machine library or the System ones; the job follows the library's. Edit it there.";
    POST: "Post",
        "The controller its programs are written for: its machine's. Change it on the machine, in the machine library.";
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

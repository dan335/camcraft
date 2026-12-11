//! An NC program's panel: the machine it is for and its post processor,
//! where its files go and what they are named, and the setups it writes.

topics! {
    MACHINE_CARD: "Machine",
        "The machine this NC program's programs are for, and the post processor they are written with. Both are edited in the machine library.";
    MACHINE: "Machine",
        "The machine its setups are cut on: the job's own, one of your machines or a System one. A library machine is edited in the Machines window.";
    POST_PROCESSOR: "Post processor",
        "The controller its programs are written for. It is the machine's: change it on the machine, in the machine library.";
    TOOL_NUMBERS: "Tool numbers",
        "Each tool's number in this machine's changer, for every NC program on it. Left empty, the tool's own number.";
    FILES_CARD: "Files",
        "What Post writes, and where: the folder, one file for each setup, each operation or each tool, and the names they get.";
    FOLDER: "Folder",
        "Where its programs are written: beside the job file unless Choose… puts them elsewhere.";
    FILES: "Programs",
        "One file for each setup, the tools changed inside it; one for each operation; or one for each tool, for changing and zeroing tools by hand between files.";
    WRITES: "Writes",
        "The files Post writes into the folder, named as they will be. An operation turned off, or that cuts nothing, writes none.";
    AUTO: "Post automatically",
        "Writes its programs once every setup it writes is generated and passes its checks. Never where a check failed.";
    SETUPS: "Setups",
        "The job's setups. A ticked one is written by this NC program, at its work offset and under its file name.";
    SETUP: "Setup",
        "Ticked, this NC program writes the setup. Unticked, it leaves it out.";
    WCS: "Work offset",
        "Which of the machine's work offsets the setup is cut at. Touch off into the same one.";
    FILE: "File name",
        "What the setup's programs are named after: letters, digits, - and _. Left empty, the setup's own name.";
    OPERATIONS: "Operations",
        "Which of the setup's operations it writes. All takes those added later too.";
}

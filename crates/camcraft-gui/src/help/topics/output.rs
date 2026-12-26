//! An NC program's panel: the machine it is for and its post processor,
//! where its files go and what they are named, and the setups it writes.

topics! {
    MACHINE_CARD: "Machine",
        "The machine this NC program is for, and the post processor that writes it. You change both in the machine library.";
    MACHINE: "Machine",
        "The machine its setups are cut on: the job's own, one of your machines or a System one. You change a library machine in the Machines window.";
    POST_PROCESSOR: "Post processor",
        "The controller its programs are written for. It belongs to the machine, so change it on the machine, in the machine library.";
    TOOLS_CARD: "Tools",
        "The tools this NC program uses, and the T number it calls each one by. The numbers come from the machine's tool table where it has the tool.";
    TOOL_NUMBER: "Tool number",
        "The number this program calls the tool by. A number you type, or Replace sets, is for this job only. The machine's tool table stays as it is.";
    FILES_CARD: "Files",
        "What Post writes, and where: the folder, one file for each setup, operation or tool, and the files' names.";
    FOLDER: "Folder",
        "Where its programs are written. They go beside the job file, unless you choose another folder with Choose….";
    FILES: "Programs",
        "One file for each setup, with tool changes inside it. Or one for each operation. Or one for each tool, if you change and zero tools by hand between files.";
    WRITES: "Writes",
        "The files Post writes into the folder, with the names they will have. An operation that is turned off, or that cuts nothing, writes no file.";
    AUTO: "Post automatically",
        "Writes its programs once every setup it writes is generated and passes its checks. It never writes them when a check failed.";
    SETUPS: "Setups",
        "The job's setups. This NC program writes each ticked one, at its work offset and under its file name.";
    SETUP: "Setup",
        "When it is ticked, this NC program writes the setup. When it is not, the setup is left out.";
    WCS: "Work offset",
        "Which of the machine's work offsets the setup is cut at. Touch off into the same one.";
    FILE: "File name",
        "The name of the setup's program files: letters, digits, - and _. If it is empty, the setup's name is used.";
    OPERATIONS: "Operations",
        "Which of the setup's operations it writes. All includes operations you add later.";
}

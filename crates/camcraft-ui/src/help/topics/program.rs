//! A job's machine's panel, and a program's: the post processor, how programs
//! are made into files, which setups are cut, and where a program's files go and
//! what they are named.

topics! {
    MACHINE_CARD: "Machine",
        "The machine these programs are for, and its post processor. You change both in the machine library.";
    MACHINE: "Machine",
        "The machine these setups are cut on. You change what it is in the machine library, under Machines.";
    POST_PROCESSOR: "Post processor",
        "It writes programs in your controller's language. It belongs to the machine, so change it in the machine library.";
    TOOLS_CARD: "Tools",
        "The tools used on this machine, and the T number its programs call each one by. The numbers come from the machine's tool table where it has the tool.";
    TOOL_NUMBER: "Tool number",
        "The number this program calls the tool by. A number you type, or Replace sets, is for this job only. The machine's tool table stays as it is.";
    FILES_CARD: "Files",
        "How this machine's programs are made into files. To change a program's folder or file name, click it under the machine.";
    FOLDER: "Folder",
        "Where this program's files are written. They go beside the job file, unless you choose another folder with Choose….";
    FILES: "Programs",
        "One file for each setup, with tool changes inside it. Or one for each operation. Or one for each tool, if you change and zero tools by hand between files.";
    WRITES: "Writes",
        "The files Post writes, with the names they will have. An operation that is turned off, or that cuts nothing, writes no file.";
    AUTO: "Post automatically",
        "Writes each of this machine's programs once its setup is generated and passes its checks. It never writes one when a check failed.";
    SETUPS: "Setups",
        "The job's setups. Each ticked one is cut on this machine, and has a program under it in the tree.";
    SETUP: "Setup",
        "When it is ticked, this machine cuts the setup. When it is not, the setup stays in the job.";
    WCS: "Work offset",
        "Which of the machine's work offsets the setup is cut at. Touch off into the same one.";
    FILE: "File name",
        "The name of the program's files: letters, digits, - and _. If it is empty, the setup's name is used.";
    OPERATIONS: "Operations",
        "Which of the setup's operations it does. All includes operations you add later.";
}

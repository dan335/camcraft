//! The job's variables and its unit, and a formula kept in a number field.

topics! {
    VARIABLES: "Variables",
        "Names given a number or a formula, such as stock_height = 1.5, that any number field of the job can read in a formula.";
    NAME: "Name",
        "What formulas read it by: a letter or _ first, then letters, digits and _. Renamed, every formula reading it follows.";
    FORMULA: "Number or formula",
        "A number, or a formula of other variables, such as (stock_height - 1.2) / 2. A number without a unit is in the job's unit.";
    VALUE: "Comes to",
        "What it works out to: a length in the units the app shows, or a plain number.";
    JOB_UNIT: "Unit",
        "What this job's lengths are shown and typed in, and a bare number in a formula means. Changed, formulas get the old unit written in, so nothing moves.";
}

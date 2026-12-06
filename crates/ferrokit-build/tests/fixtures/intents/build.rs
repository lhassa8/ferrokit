use ferrokit_build::{Intent, Param, Returns};

fn main() {
    // No swift/ folder: only the generated Swift.
    ferrokit_build::intents(vec![
        Intent::new("RowCount", "Row Count")
            .description("Counts the rows of a table.")
            .param(Param::file("database", "Database"))
            .param(Param::text("table", "Table"))
            .param(Param::boolean("exact", "Exact").optional())
            .summary("Count the rows of {table} in {database}")
            .returns(Returns::Number)
            .app_shortcut(&["Count rows in {app}"], "Row Count", "number"),
        Intent::new("OpenThing", "Open Thing").param(Param::text("what", "What").multiline()).opens_app(),
    ])
    .compile();
}

//! The tools of the root README's example, beside the shared named tools: `list_invoices` as
//! the README defines it, and `help`, a tool whose name a program's own tool listing also uses.

use wasiverse::tools::{Tool, Value as ToolValue};

const LIST_INVOICES_SCHEMA: &str = r#"{"type": "object", "properties": {"region": {"type":
    "string", "description": "The region's name, such as \"EMEA\"."}}, "required": ["region"],
    "additionalProperties": false}"#;
const HELP_SCHEMA: &str = r#"{"type": "object", "properties": {"topic": {"type": "string"}},
    "required": ["topic"], "additionalProperties": false}"#;

/// The README's invoices: region, amount, and whether each is overdue.
const INVOICES: [(&str, i64, bool); 4] = [
    ("EMEA", 1200, true),
    ("EMEA", 800, false),
    ("APAC", 450, true),
    ("EMEA", 300, true),
];

pub fn readme_tools() -> Vec<Tool> {
    let schema = |text: &str| ToolValue::parse(text).expect("a tool schema");
    let list_invoices = Tool::new(
        "list_invoices",
        "List the invoices of a region.",
        schema(LIST_INVOICES_SCHEMA),
        |a| {
            let region = a
                .get("region")
                .and_then(ToolValue::as_str)
                .unwrap_or_default();
            let rows = INVOICES
                .iter()
                .filter(|(r, _, _)| *r == region)
                .map(|(r, amount, overdue)| {
                    ToolValue::Object(vec![
                        ("region".into(), ToolValue::from(*r)),
                        ("amount".into(), ToolValue::Int(*amount)),
                        ("overdue".into(), ToolValue::Bool(*overdue)),
                    ])
                })
                .collect();
            Ok(ToolValue::Array(rows))
        },
    );
    let help = Tool::new(
        "help",
        "Answer a question about a topic.",
        schema(HELP_SCHEMA),
        |a| {
            let topic = a
                .get("topic")
                .and_then(ToolValue::as_str)
                .unwrap_or_default();
            Ok(ToolValue::from(format!("help on {topic}").as_str()))
        },
    );
    [list_invoices, help]
        .into_iter()
        .map(|t| t.expect("a README tool"))
        .collect()
}

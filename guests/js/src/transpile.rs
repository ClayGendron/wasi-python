//! TypeScript and JSX transpilation via OXC (`oxc_parser`, `oxc_semantic`, `oxc_transformer`, `oxc_codegen`).

use oxc_allocator::Allocator;
use oxc_codegen::Codegen;
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::SourceType;
use oxc_transformer::{JsxRuntime, TransformOptions, Transformer};
use std::path::Path;

pub fn transpile_ts(source: &str, filename: &str) -> Result<String, String> {
    let allocator = Allocator::default();
    let path = Path::new(filename);
    let source_type = SourceType::from_path(path).unwrap_or_else(|_| SourceType::ts());
    let ret = Parser::new(&allocator, source, source_type).parse();
    if !ret.diagnostics.is_empty() {
        let msgs: Vec<String> = ret.diagnostics.iter().map(ToString::to_string).collect();
        return Err(msgs.join("\n"));
    }
    let mut program = ret.program;
    let scoping = SemanticBuilder::new()
        .build(&program)
        .semantic
        .into_scoping();
    let mut options = TransformOptions::default();
    options.jsx.runtime = JsxRuntime::Classic;
    let tr = Transformer::new(&allocator, path, &options).build_with_scoping(scoping, &mut program);
    if !tr.diagnostics.is_empty() {
        let msgs: Vec<String> = tr.diagnostics.iter().map(ToString::to_string).collect();
        return Err(msgs.join("\n"));
    }
    Ok(Codegen::new().build(&program).code)
}

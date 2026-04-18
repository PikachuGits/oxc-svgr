use oxc_allocator::Allocator;
use oxc_codegen::{Codegen, CodegenOptions};
use oxc_parser::Parser;
use oxc_span::SourceType;

pub fn format_with_oxc(code: &str, ext: &str) -> anyhow::Result<String> {
    let allocator = Allocator::default();
    let source_type = match ext {
        "ts" => SourceType::from_path("file.ts")?,
        "tsx" => SourceType::from_path("file.tsx")?,
        "jsx" => SourceType::from_path("file.jsx")?,
        "js" => SourceType::from_path("file.js")?,
        _ => SourceType::from_path("file.jsx")?,
    };

    let ret = Parser::new(&allocator, code, source_type).parse();
    if !ret.errors.is_empty() {
        anyhow::bail!("oxc 解析失败");
    }

    let codegen = Codegen::new().with_options(CodegenOptions {
        single_quote: false,
        ..CodegenOptions::default()
    });
    let out = codegen.build(&ret.program);
    Ok(out.code)
}

use std::path::Path;

use anyhow::Context;
use handlebars::Handlebars;
use serde::Serialize;

use crate::config::{ExportType, OxcSvgrConfig};
use crate::format::format_with_oxc;

const DEFAULT_TEMPLATE_JS: &str = r#"import * as React from "react";

const {{componentName}} = (props) => (
{{{jsx}}}
);

{{{exportStmt}}}
"#;

const DEFAULT_TEMPLATE_TS: &str = r#"import * as React from "react";
import type { SVGProps } from "react";

const {{componentName}} = (props: SVGProps<SVGSVGElement>) => (
{{{jsx}}}
);

{{{exportStmt}}}
"#;

const DEFAULT_TEMPLATE_TS_REF: &str = r#"import * as React from "react";
import type { SVGProps } from "react";

const {{componentName}} = React.forwardRef<SVGSVGElement, SVGProps<SVGSVGElement>>((props, ref) => (
{{{jsx}}}
));

{{{exportStmt}}}
"#;

const DEFAULT_TEMPLATE_JS_REF: &str = r#"import * as React from "react";

const {{componentName}} = React.forwardRef((props, ref) => (
{{{jsx}}}
));

{{{exportStmt}}}
"#;

#[derive(Debug)]
pub struct TemplateEngine {
    hb: Handlebars<'static>,
    custom_template: Option<String>,
}

impl TemplateEngine {
    pub fn new(custom_template_path: Option<&Path>) -> anyhow::Result<Self> {
        let mut hb = Handlebars::new();
        hb.register_escape_fn(handlebars::no_escape);

        let custom_template = match custom_template_path {
            Some(p) => Some(
                std::fs::read_to_string(p)
                    .with_context(|| format!("读取模板文件失败: {}", p.display()))?,
            ),
            None => None,
        };

        Ok(Self {
            hb,
            custom_template,
        })
    }

    pub fn render(
        &self,
        component_name: &str,
        jsx: &str,
        jsx_children: &str,
        svg_view_box: Option<&str>,
        svg_width: Option<&str>,
        svg_height: Option<&str>,
        config: &OxcSvgrConfig,
    ) -> anyhow::Result<String> {
        let export_stmt = build_export_stmt(component_name, config);
        let svg_width_number = svg_width.and_then(parse_number);
        let svg_height_number = svg_height.and_then(parse_number);
        let data = TemplateData {
            component_name,
            jsx,
            jsx_children,
            export_stmt: &export_stmt,
            svg_view_box: svg_view_box.unwrap_or(""),
            svg_width: svg_width.unwrap_or(""),
            svg_height: svg_height.unwrap_or(""),
            svg_width_number,
            svg_height_number,
            typescript: config.typescript,
            memo: config.memo,
            r#ref: config.r#ref,
        };

        let tpl = if let Some(t) = self.custom_template.as_deref() {
            t
        } else {
            match (config.typescript, config.r#ref) {
                (true, true) => DEFAULT_TEMPLATE_TS_REF,
                (true, false) => DEFAULT_TEMPLATE_TS,
                (false, true) => DEFAULT_TEMPLATE_JS_REF,
                (false, false) => DEFAULT_TEMPLATE_JS,
            }
        };

        let mut code = self.hb.render_template(tpl, &data)?;

        if config.memo {
            code = wrap_memo(&code, component_name, config)?;
        }

        if config.prettier {
            let ext = if config.typescript { "tsx" } else { "jsx" };
            if let Ok(formatted) = format_with_oxc(&code, ext) {
                code = formatted;
            }
        }

        Ok(code)
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct TemplateData<'a> {
    component_name: &'a str,
    jsx: &'a str,
    jsx_children: &'a str,
    export_stmt: &'a str,
    svg_view_box: &'a str,
    svg_width: &'a str,
    svg_height: &'a str,
    svg_width_number: Option<f64>,
    svg_height_number: Option<f64>,
    typescript: bool,
    memo: bool,
    r#ref: bool,
}

fn build_export_stmt(component_name: &str, config: &OxcSvgrConfig) -> String {
    match config.export_type {
        ExportType::Default => format!("export default {component_name};"),
        ExportType::Named => {
            let name = config.named_export.as_deref().unwrap_or(component_name);
            format!("export {{ {component_name} as {name} }};")
        }
    }
}

fn wrap_memo(code: &str, component_name: &str, config: &OxcSvgrConfig) -> anyhow::Result<String> {
    if config.export_type != ExportType::Default {
        return Ok(code.to_string());
    }

    let target = format!("export default {component_name};");
    if !code.contains(&target) {
        return Ok(code.to_string());
    }
    Ok(code.replace(
        &target,
        &format!("export default React.memo({component_name});"),
    ))
}

fn parse_number(v: &str) -> Option<f64> {
    let v = v.trim();
    if v.is_empty() {
        return None;
    }
    if v.chars().all(|c| c.is_ascii_digit()) {
        return v.parse::<f64>().ok();
    }
    if v.chars().all(|c| c.is_ascii_digit() || c == '.') && v.matches('.').count() <= 1 {
        return v.parse::<f64>().ok();
    }
    None
}

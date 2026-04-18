use std::path::Path;

use indexmap::IndexMap;
use regex::Regex;

use crate::config::{ExpandProps, OxcSvgrConfig, StyleMode};
use crate::name::filename_to_component_name;
use crate::svg::{SvgElement, SvgNode};

#[derive(Debug, Clone)]
pub struct ConvertInput<'a> {
    pub svg_source: &'a str,
    pub file_stem_for_name: &'a str,
    pub config: &'a OxcSvgrConfig,
}

#[derive(Debug, Clone)]
pub struct ConvertOutput {
    pub component_name: String,
    pub code: String,
}

pub fn convert_svg_to_component(
    input: ConvertInput<'_>,
    template: &crate::template::TemplateEngine,
) -> anyhow::Result<ConvertOutput> {
    let mut root = crate::svg::parse_svg(input.svg_source)?;

    if input.config.remove_style_element {
        remove_style_elements(&mut root);
    }

    if input.config.icon {
        apply_icon_defaults(&mut root);
    }

    apply_root_svg_props(&mut root, &input.config.svg_props);

    if input.config.r#ref {
        inject_root_ref(&mut root);
    }

    let component_name = filename_to_component_name(input.file_stem_for_name);
    let jsx = render_jsx(&root, input.config, 0, true)?;
    let jsx_children = render_children_jsx(&root, input.config, 2)?;
    let svg_view_box = get_attr_value(&root, "viewBox");
    let svg_width = get_attr_value(&root, "width");
    let svg_height = get_attr_value(&root, "height");
    let rendered = template.render(
        &component_name,
        &jsx,
        &jsx_children,
        svg_view_box.as_deref(),
        svg_width.as_deref(),
        svg_height.as_deref(),
        input.config,
    )?;

    Ok(ConvertOutput {
        component_name,
        code: rendered,
    })
}

pub fn suggested_output_ext(config: &OxcSvgrConfig) -> &'static str {
    if config.typescript { "tsx" } else { "jsx" }
}

pub fn default_outfile_name(input_path: &Path, config: &OxcSvgrConfig) -> String {
    let ext = config
        .ext
        .as_deref()
        .unwrap_or_else(|| suggested_output_ext(config));
    let stem = input_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("SvgComponent");
    format!("{stem}.{ext}")
}

fn remove_style_elements(el: &mut SvgElement) {
    el.children.retain(|c| match c {
        SvgNode::Element(e) => e.name != "style",
        _ => true,
    });
    for child in &mut el.children {
        if let SvgNode::Element(e) = child {
            remove_style_elements(e);
        }
    }
}

fn apply_icon_defaults(root: &mut SvgElement) {
    upsert_attr(root, "width", "1em");
    upsert_attr(root, "height", "1em");
}

fn apply_root_svg_props(root: &mut SvgElement, svg_props: &IndexMap<String, String>) {
    for (k, v) in svg_props {
        upsert_attr(root, k, v);
    }
}

fn inject_root_ref(root: &mut SvgElement) {
    if root.attributes.iter().any(|(k, _)| k == "__oxc_svgr_ref") {
        return;
    }
    root.attributes
        .push(("__oxc_svgr_ref".to_string(), "ref".to_string()));
}

fn upsert_attr(root: &mut SvgElement, key: &str, value: &str) {
    if let Some((_, v)) = root.attributes.iter_mut().find(|(k, _)| k == key) {
        *v = value.to_string();
    } else {
        root.attributes.push((key.to_string(), value.to_string()));
    }
}

fn render_jsx(
    el: &SvgElement,
    config: &OxcSvgrConfig,
    indent: usize,
    is_root_svg: bool,
) -> anyhow::Result<String> {
    let indent_str = "  ".repeat(indent);
    let mut out = String::new();
    out.push_str(&indent_str);
    out.push('<');
    out.push_str(&el.name);

    let attrs = render_attributes(el, config, is_root_svg)?;
    if !attrs.is_empty() {
        out.push(' ');
        out.push_str(&attrs);
    }

    if el.children.is_empty() {
        out.push_str(" />");
        return Ok(out);
    }

    out.push('>');

    let has_element_child = el.children.iter().any(|c| matches!(c, SvgNode::Element(_)));
    if has_element_child {
        out.push('\n');
    }

    for child in &el.children {
        match child {
            SvgNode::Text(t) => {
                if has_element_child {
                    out.push_str(&"  ".repeat(indent + 1));
                }
                out.push_str(&escape_jsx_text(t));
                if has_element_child {
                    out.push('\n');
                }
            }
            SvgNode::Element(e) => {
                out.push_str(&render_jsx(e, config, indent + 1, false)?);
                out.push('\n');
            }
        }
    }

    if has_element_child {
        out.push_str(&indent_str);
    }
    out.push_str("</");
    out.push_str(&el.name);
    out.push('>');
    Ok(out)
}

fn render_children_jsx(
    el: &SvgElement,
    config: &OxcSvgrConfig,
    indent: usize,
) -> anyhow::Result<String> {
    let mut out = String::new();
    let has_element_child = el.children.iter().any(|c| matches!(c, SvgNode::Element(_)));

    for child in &el.children {
        match child {
            SvgNode::Text(t) => {
                if has_element_child {
                    out.push_str(&"  ".repeat(indent));
                }
                out.push_str(&escape_jsx_text(t));
                out.push('\n');
            }
            SvgNode::Element(e) => {
                out.push_str(&render_jsx(e, config, indent, false)?);
                out.push('\n');
            }
        }
    }

    Ok(out.trim_end().to_string())
}

fn get_attr_value(el: &SvgElement, key: &str) -> Option<String> {
    el.attributes
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.clone())
}

fn render_attributes(
    el: &SvgElement,
    config: &OxcSvgrConfig,
    is_root_svg: bool,
) -> anyhow::Result<String> {
    let mut parts: Vec<String> = Vec::new();

    let mut attrs: Vec<(String, String)> = el.attributes.clone();
    if is_root_svg {
        match config.expand_props {
            ExpandProps::Start => parts.push("{...props}".to_string()),
            ExpandProps::End | ExpandProps::None => {}
        }
    }

    for (raw_k, raw_v) in attrs.drain(..) {
        if raw_k == "__oxc_svgr_ref" {
            parts.push("ref={ref}".to_string());
            continue;
        }
        if is_root_svg
            && config.expand_props == ExpandProps::End
            && raw_k == "__oxc_svgr_props_end_marker"
        {
            continue;
        }

        let k = map_attr_name(&raw_k, &config.attr_map);
        let v = replace_attr_value(raw_v, &config.replace_attr_values);

        if k == "style" && config.style == StyleMode::Object {
            if let Some(obj) = style_string_to_object_literal(&v) {
                parts.push(format!("style={{{obj}}}"));
                continue;
            }
        }

        if should_emit_expression_value(&v) {
            parts.push(format!("{k}={v}"));
        } else {
            parts.push(format!("{k}=\"{}\"", escape_jsx_attr_value(&v)));
        }
    }

    if is_root_svg && config.expand_props == ExpandProps::End {
        parts.push("{...props}".to_string());
    }

    Ok(parts.join(" "))
}

fn replace_attr_value(mut v: String, replace_map: &IndexMap<String, String>) -> String {
    if let Some(replaced) = replace_map.get(&v) {
        return replaced.clone();
    }
    if let Some(replaced) = replace_map.get(v.as_str()) {
        v = replaced.clone();
    }
    v
}

fn map_attr_name(raw: &str, custom_map: &IndexMap<String, String>) -> String {
    if let Some(mapped) = custom_map.get(raw) {
        return mapped.clone();
    }

    match raw {
        "class" => return "className".to_string(),
        _ => {}
    }

    if raw.starts_with("data-") || raw.starts_with("aria-") {
        return raw.to_string();
    }

    if raw.contains(':') {
        let mut s = String::new();
        for (i, part) in raw.split(':').enumerate() {
            if i == 0 {
                s.push_str(part);
            } else {
                s.push_str(&kebab_to_camel(part, true));
            }
        }
        return s;
    }

    if raw.contains('-') {
        return kebab_to_camel(raw, false);
    }

    raw.to_string()
}

fn kebab_to_camel(s: &str, capitalize_first: bool) -> String {
    let mut out = String::new();
    for (i, part) in s.split('-').enumerate() {
        if i == 0 && !capitalize_first {
            out.push_str(part);
        } else {
            let mut chars = part.chars();
            if let Some(first) = chars.next() {
                out.push_str(&first.to_uppercase().to_string());
                out.push_str(chars.as_str());
            }
        }
    }
    out
}

fn should_emit_expression_value(v: &str) -> bool {
    let v = v.trim();
    v.starts_with('{') && v.ends_with('}')
}

fn escape_jsx_attr_value(v: &str) -> String {
    v.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn escape_jsx_text(v: &str) -> String {
    v.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn style_string_to_object_literal(style: &str) -> Option<String> {
    let re = Regex::new(r"(?i)\s*([^:;]+)\s*:\s*([^;]+)\s*;?\s*").ok()?;
    let mut pairs = Vec::new();
    for cap in re.captures_iter(style) {
        let key = cap.get(1)?.as_str().trim();
        let val = cap.get(2)?.as_str().trim();
        if key.is_empty() || val.is_empty() {
            continue;
        }
        let js_key = kebab_to_camel(key, false);
        let js_val = format!("\"{}\"", escape_jsx_attr_value(val));
        pairs.push(format!("{js_key}: {js_val}"));
    }
    if pairs.is_empty() {
        None
    } else {
        Some(format!("{{ {} }}", pairs.join(", ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::OxcSvgrConfig;

    #[test]
    fn attr_mapping_basic() {
        let cfg = OxcSvgrConfig::default();
        assert_eq!(map_attr_name("fill-rule", &cfg.attr_map), "fillRule");
        assert_eq!(map_attr_name("clip-rule", &cfg.attr_map), "clipRule");
        assert_eq!(map_attr_name("class", &cfg.attr_map), "className");
        assert_eq!(map_attr_name("aria-hidden", &cfg.attr_map), "aria-hidden");
        assert_eq!(map_attr_name("xlink:href", &cfg.attr_map), "xlinkHref");
    }

    #[test]
    fn style_to_object() {
        let obj = style_string_to_object_literal("font-size: 12px; fill: red;").unwrap();
        assert!(obj.contains("fontSize"));
        assert!(obj.contains("fill"));
    }
}

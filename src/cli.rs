use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::Context;
use clap::{Parser, ValueEnum};

use crate::config::{ExpandProps, ExportType, OxcSvgrConfig, StyleMode, load_config};
use crate::convert::{convert_svg_to_component, default_outfile_name};
use crate::template::TemplateEngine;

#[derive(Debug, Clone, ValueEnum)]
#[clap(rename_all = "kebab-case")]
pub enum ExpandPropsArg {
    Start,
    End,
    None,
}

impl From<ExpandPropsArg> for ExpandProps {
    fn from(value: ExpandPropsArg) -> Self {
        match value {
            ExpandPropsArg::Start => Self::Start,
            ExpandPropsArg::End => Self::End,
            ExpandPropsArg::None => Self::None,
        }
    }
}

#[derive(Debug, Clone, ValueEnum)]
#[clap(rename_all = "kebab-case")]
pub enum ExportTypeArg {
    Default,
    Named,
}

impl From<ExportTypeArg> for ExportType {
    fn from(value: ExportTypeArg) -> Self {
        match value {
            ExportTypeArg::Default => Self::Default,
            ExportTypeArg::Named => Self::Named,
        }
    }
}

#[derive(Debug, Clone, ValueEnum)]
#[clap(rename_all = "kebab-case")]
pub enum StyleModeArg {
    String,
    Object,
}

impl From<StyleModeArg> for StyleMode {
    fn from(value: StyleModeArg) -> Self {
        match value {
            StyleModeArg::String => Self::String,
            StyleModeArg::Object => Self::Object,
        }
    }
}

#[derive(Debug, Parser)]
#[command(
    name = "oxc-svgr",
    version,
    about = "基于 Oxc 工具链的 SVG -> React 组件转换器"
)]
pub struct Args {
    #[arg(value_name = "INPUT")]
    pub inputs: Vec<PathBuf>,

    #[arg(long, value_name = "NAME")]
    pub stdin_filename: Option<String>,

    #[arg(short = 'd', long, value_name = "DIR")]
    pub out_dir: Option<PathBuf>,

    #[arg(long, value_name = "EXT")]
    pub ext: Option<String>,

    #[arg(long)]
    pub typescript: bool,

    #[arg(long)]
    pub icon: bool,

    #[arg(long, value_enum)]
    pub expand_props: Option<ExpandPropsArg>,

    #[arg(long)]
    pub r#ref: bool,

    #[arg(long)]
    pub memo: bool,

    #[arg(long, value_enum)]
    pub export_type: Option<ExportTypeArg>,

    #[arg(long)]
    pub named_export: Option<String>,

    #[arg(long, value_enum)]
    pub style: Option<StyleModeArg>,

    #[arg(long)]
    pub remove_style_element: bool,

    #[arg(long)]
    pub no_prettier: bool,

    #[arg(long, value_name = "FILE")]
    pub template: Option<PathBuf>,

    #[arg(long, value_name = "FILE")]
    pub config: Option<PathBuf>,

    #[arg(long, value_parser = parse_kv, value_name = "K=V")]
    pub svg_props: Vec<(String, String)>,

    #[arg(long, value_parser = parse_kv, value_name = "K=V")]
    pub attr_map: Vec<(String, String)>,

    #[arg(long, value_parser = parse_kv, value_name = "FROM=TO")]
    pub replace_attr_values: Vec<(String, String)>,
}

pub fn run(args: Args) -> anyhow::Result<()> {
    let resolved = load_config(args.config.as_deref())?;
    let mut cfg = resolved.config;

    apply_cli_overrides(&mut cfg, &args);
    resolve_config_paths(&mut cfg, resolved.config_dir.as_deref());

    let template_path = resolve_template_path(
        resolved.config_dir.as_deref(),
        cfg.template.as_deref(),
        args.template.as_deref(),
    );
    let template = TemplateEngine::new(template_path.as_deref())?;

    let effective_out_dir = args.out_dir.clone().or_else(|| cfg.out_dir.clone());

    if args.inputs.len() == 1 && args.inputs[0].as_os_str() == "-" {
        let mut svg_source = String::new();
        std::io::stdin().read_to_string(&mut svg_source)?;
        let file_stem_for_name = args.stdin_filename.as_deref().unwrap_or("SvgComponent.svg");
        let out = convert_svg_to_component(
            crate::convert::ConvertInput {
                svg_source: &svg_source,
                file_stem_for_name,
                config: &cfg,
            },
            &template,
        )?;
        if let Some(out_dir) = effective_out_dir.as_deref() {
            std::fs::create_dir_all(out_dir)?;
            let outfile = format!(
                "{}.{}",
                crate::name::filename_to_component_name(file_stem_for_name),
                cfg.ext
                    .as_deref()
                    .unwrap_or(crate::convert::suggested_output_ext(&cfg))
            );
            std::fs::write(out_dir.join(outfile), out.code)?;
        } else {
            print!("{}", out.code);
        }
        return Ok(());
    }

    let effective_inputs: Vec<PathBuf> = if args.inputs.is_empty() {
        cfg.inputs.clone()
    } else {
        args.inputs.clone()
    };

    if effective_inputs.is_empty() {
        anyhow::bail!("缺少输入：请传入 SVG 文件/目录，或在配置文件中设置 inputs");
    }

    let include_patterns: Vec<String> = if cfg.include.is_empty() {
        vec!["**/*.svg".to_string(), "**/*.SVG".to_string()]
    } else {
        cfg.include.clone()
    };

    let inputs = expand_inputs(&effective_inputs, &include_patterns)?;

    if effective_out_dir.is_none() && inputs.len() != 1 {
        anyhow::bail!("多个输入时需要指定 --out-dir");
    }

    if let Some(out_dir) = effective_out_dir.as_deref() {
        std::fs::create_dir_all(out_dir)?;
    }

    for input in inputs {
        let svg_source = std::fs::read_to_string(&input.path)
            .with_context(|| format!("读取 SVG 文件失败: {}", input.path.display()))?;
        let file_stem_for_name = input
            .path
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or("SvgComponent");

        let out = convert_svg_to_component(
            crate::convert::ConvertInput {
                svg_source: &svg_source,
                file_stem_for_name,
                config: &cfg,
            },
            &template,
        )?;

        if let Some(out_dir) = effective_out_dir.as_deref() {
            let outfile = default_outfile_name(&input.path, &cfg);
            let out_path = build_out_path(out_dir, &input, &outfile)?;
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(out_path, out.code)?;
        } else {
            print!("{}", out.code);
        }
    }

    Ok(())
}

fn apply_cli_overrides(cfg: &mut OxcSvgrConfig, args: &Args) {
    if args.typescript {
        cfg.typescript = true;
    }
    if args.icon {
        cfg.icon = true;
    }
    if let Some(v) = &args.ext {
        cfg.ext = Some(v.clone());
    }
    if let Some(v) = args.expand_props.clone() {
        cfg.expand_props = v.into();
    }
    if args.r#ref {
        cfg.r#ref = true;
    }
    if args.memo {
        cfg.memo = true;
    }
    if let Some(v) = args.export_type.clone() {
        cfg.export_type = v.into();
    }
    if let Some(v) = &args.named_export {
        cfg.named_export = Some(v.clone());
    }
    if let Some(v) = args.style.clone() {
        cfg.style = v.into();
    }
    if args.remove_style_element {
        cfg.remove_style_element = true;
    }
    if args.no_prettier {
        cfg.prettier = false;
    }
    if let Some(v) = &args.template {
        cfg.template = Some(v.clone());
    }

    for (k, v) in &args.svg_props {
        cfg.svg_props.insert(k.clone(), v.clone());
    }
    for (k, v) in &args.attr_map {
        cfg.attr_map.insert(k.clone(), v.clone());
    }
    for (k, v) in &args.replace_attr_values {
        cfg.replace_attr_values.insert(k.clone(), v.clone());
    }
}

fn resolve_template_path(
    config_dir: Option<&Path>,
    config_template: Option<&Path>,
    cli_template: Option<&Path>,
) -> Option<PathBuf> {
    let p = cli_template.or(config_template)?;
    if p.is_absolute() {
        return Some(p.to_path_buf());
    }
    config_dir
        .map(|d| d.join(p))
        .or_else(|| Some(p.to_path_buf()))
}

#[derive(Debug, Clone)]
struct InputFile {
    path: PathBuf,
    base_dir: Option<PathBuf>,
}

fn expand_inputs(
    inputs: &[PathBuf],
    include_patterns: &[String],
) -> anyhow::Result<Vec<InputFile>> {
    let mut out = Vec::new();
    for p in inputs {
        if p.as_os_str() == "-" {
            anyhow::bail!("stdin 仅支持单文件模式：oxc-svgr -");
        }

        let meta = std::fs::metadata(p)
            .with_context(|| format!("读取输入路径失败（不存在或无权限）: {}", p.display()))?;
        if meta.is_dir() {
            let patterns: Vec<&str> = include_patterns.iter().map(|s| s.as_str()).collect();
            let walker = globwalk::GlobWalkerBuilder::from_patterns(p, &patterns)
                .follow_links(true)
                .build()?;
            for entry in walker.into_iter().filter_map(Result::ok) {
                out.push(InputFile {
                    path: entry.path().to_path_buf(),
                    base_dir: Some(p.to_path_buf()),
                });
            }
        } else {
            out.push(InputFile {
                path: p.to_path_buf(),
                base_dir: None,
            });
        }
    }
    Ok(out)
}

fn build_out_path(
    out_dir: &Path,
    input: &InputFile,
    outfile_name: &str,
) -> anyhow::Result<PathBuf> {
    let rel_dir = if let Some(base) = input.base_dir.as_deref() {
        let rel = input.path.strip_prefix(base)?;
        rel.parent().map(Path::to_path_buf).unwrap_or_default()
    } else {
        PathBuf::new()
    };
    Ok(out_dir.join(rel_dir).join(outfile_name))
}

fn parse_kv(s: &str) -> anyhow::Result<(String, String)> {
    let (k, v) = s
        .split_once('=')
        .ok_or_else(|| anyhow::anyhow!("需要使用 K=V 格式: {s}"))?;
    Ok((k.trim().to_string(), v.trim().to_string()))
}

fn resolve_config_paths(cfg: &mut OxcSvgrConfig, config_dir: Option<&Path>) {
    let Some(config_dir) = config_dir else {
        return;
    };

    for p in &mut cfg.inputs {
        if !p.is_absolute() {
            *p = config_dir.join(&*p);
        }
    }

    if let Some(out_dir) = cfg.out_dir.take() {
        cfg.out_dir = Some(if out_dir.is_absolute() {
            out_dir
        } else {
            config_dir.join(out_dir)
        });
    }
}

use std::path::{Path, PathBuf};

use anyhow::Context;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExpandProps {
    Start,
    End,
    None,
}

impl Default for ExpandProps {
    fn default() -> Self {
        Self::End
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExportType {
    Default,
    Named,
}

impl Default for ExportType {
    fn default() -> Self {
        Self::Default
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StyleMode {
    String,
    Object,
}

impl Default for StyleMode {
    fn default() -> Self {
        Self::String
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct OxcSvgrConfig {
    pub inputs: Vec<PathBuf>,
    pub out_dir: Option<PathBuf>,
    pub include: Vec<String>,
    pub typescript: bool,
    pub icon: bool,
    pub expand_props: ExpandProps,
    pub r#ref: bool,
    pub memo: bool,
    pub export_type: ExportType,
    pub named_export: Option<String>,
    pub style: StyleMode,
    pub remove_style_element: bool,
    pub prettier: bool,
    pub template: Option<PathBuf>,
    pub ext: Option<String>,
    pub svg_props: IndexMap<String, String>,
    pub attr_map: IndexMap<String, String>,
    pub replace_attr_values: IndexMap<String, String>,
}

impl Default for OxcSvgrConfig {
    fn default() -> Self {
        Self {
            inputs: Vec::new(),
            out_dir: None,
            include: Vec::new(),
            typescript: false,
            icon: false,
            expand_props: ExpandProps::default(),
            r#ref: false,
            memo: false,
            export_type: ExportType::default(),
            named_export: None,
            style: StyleMode::default(),
            remove_style_element: false,
            prettier: true,
            template: None,
            ext: None,
            svg_props: IndexMap::new(),
            attr_map: IndexMap::new(),
            replace_attr_values: IndexMap::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ResolvedConfig {
    pub config: OxcSvgrConfig,
    pub config_dir: Option<PathBuf>,
}

pub fn load_config(path: Option<&Path>) -> anyhow::Result<ResolvedConfig> {
    let Some(path) = path else {
        return Ok(ResolvedConfig {
            config: OxcSvgrConfig::default(),
            config_dir: None,
        });
    };

    let content = std::fs::read_to_string(path)
        .with_context(|| format!("读取配置文件失败: {}", path.display()))?;
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let config: OxcSvgrConfig = match ext.as_str() {
        "json" => serde_json::from_str(&content)
            .with_context(|| format!("解析 JSON 配置失败: {}", path.display()))?,
        "yaml" | "yml" => serde_yaml::from_str(&content)
            .with_context(|| format!("解析 YAML 配置失败: {}", path.display()))?,
        "toml" => toml::from_str(&content)
            .with_context(|| format!("解析 TOML 配置失败: {}", path.display()))?,
        _ => anyhow::bail!("不支持的配置文件类型: {path:?}"),
    };

    Ok(ResolvedConfig {
        config_dir: path.parent().map(Path::to_path_buf),
        config,
    })
}

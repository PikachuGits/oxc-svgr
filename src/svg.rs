use roxmltree::Node;

#[derive(Debug, Clone, PartialEq)]
pub enum SvgNode {
    Element(SvgElement),
    Text(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct SvgElement {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<SvgNode>,
}

pub fn parse_svg(svg: &str) -> anyhow::Result<SvgElement> {
    let doc = roxmltree::Document::parse(svg)?;
    let root = doc
        .root()
        .children()
        .find(|n| n.is_element())
        .ok_or_else(|| anyhow::anyhow!("SVG 为空或缺少根元素"))?;
    to_element(root)
}

fn to_element(node: Node<'_, '_>) -> anyhow::Result<SvgElement> {
    if !node.is_element() {
        anyhow::bail!("期望 element 节点");
    }

    let name = node.tag_name().name().to_string();
    let mut attributes = Vec::new();
    for attr in node.attributes() {
        attributes.push((attr.name().to_string(), attr.value().to_string()));
    }

    let mut children = Vec::new();
    for child in node.children() {
        if child.is_comment() {
            continue;
        }
        if child.is_text() {
            let text = child.text().unwrap_or_default();
            if text.trim().is_empty() {
                continue;
            }
            children.push(SvgNode::Text(text.to_string()));
            continue;
        }
        if child.is_element() {
            children.push(SvgNode::Element(to_element(child)?));
        }
    }

    Ok(SvgElement {
        name,
        attributes,
        children,
    })
}

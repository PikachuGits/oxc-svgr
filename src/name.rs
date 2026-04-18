use convert_case::{Case, Casing};

pub fn filename_to_component_name(filename: &str) -> String {
    let stem = filename
        .trim()
        .trim_end_matches(".svg")
        .trim_end_matches(".SVG");
    let mut name = stem.to_case(Case::Pascal);
    if name.is_empty() {
        name = "SvgComponent".to_string();
    }
    if name.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        name = format!("Svg{name}");
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn component_name_from_filename() {
        assert_eq!(filename_to_component_name("integrate.svg"), "Integrate");
        assert_eq!(filename_to_component_name("arrow-left.svg"), "ArrowLeft");
        assert_eq!(filename_to_component_name("01-icon.svg"), "Svg01Icon");
    }
}

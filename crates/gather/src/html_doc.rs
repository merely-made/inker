use genet_static_dom::StaticDocument;

pub(crate) fn parse_declared_html(
    content_type: Option<&str>,
    body: &str,
) -> Option<StaticDocument> {
    let media_type = content_type?.split(';').next()?.trim();
    if media_type.eq_ignore_ascii_case("text/html") {
        Some(StaticDocument::parse(body))
    } else if media_type.eq_ignore_ascii_case("application/xhtml+xml") {
        Some(StaticDocument::parse_xml(body))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::parse_declared_html;

    #[test]
    fn media_type_picks_the_parser_and_ignores_parameters_and_case() {
        let xhtml = r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><title>X</title></head><body/></html>"#;
        for declared in [
            "application/xhtml+xml; charset=utf-8",
            " Application/XHTML+XML ",
        ] {
            let document = parse_declared_html(Some(declared), xhtml).expect("XHTML is declared");
            assert_eq!(crate::extract_title(&document).as_deref(), Some("X"));
        }
        assert!(parse_declared_html(Some("TEXT/HTML;charset=utf-8"), "<title>H</title>").is_some());
        for refused in [
            None,
            Some(""),
            Some("application/json"),
            Some("text/plain; x=text/html"),
        ] {
            assert!(parse_declared_html(refused, "<title>H</title>").is_none());
        }
    }
}

use crate::{Article, extract_article};

pub fn article_from_html(content_type: Option<&str>, html: &str) -> Option<Article> {
    let document = crate::html_doc::parse_declared_html(content_type, html)?;
    extract_article(&document)
}

pub fn page_text_from_html(
    content_type: Option<&str>,
    html: &str,
) -> Option<(Option<String>, String)> {
    let document = crate::html_doc::parse_declared_html(content_type, html)?;
    let title = crate::extract_title(&document).filter(|title| !title.trim().is_empty());
    Some((title, crate::extract_text(&document)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supplied_html_article_extraction_is_readable_only() {
        let article = article_from_html(
            Some("text/html; charset=utf-8"),
            r#"<!doctype html><title>Field notes</title><main><article>
                <h1>Field notes</h1>
                <p>The first paragraph carries enough prose to be a reader article.</p>
                <p>The second paragraph confirms this is content, not site chrome.</p>
            </article></main>"#,
        )
        .expect("readable supplied HTML should produce an article");
        assert_eq!(article.title.as_deref(), Some("Field notes"));
        assert!(!article.blocks.is_empty());

        assert!(article_from_html(Some("text/html"), "<nav><a href='/'>Home</a></nav>").is_none());
    }

    #[test]
    fn supplied_html_page_text_is_the_visible_body_without_script_or_style() {
        let (title, text) = page_text_from_html(
            Some("text/html; charset=utf-8"),
            "<!doctype html><title>Field notes</title><style>.x{color:red}</style>\
             <body><p>Visible lighthouse prose.</p><script>var hidden = 1;</script></body>",
        )
        .expect("declared HTML yields text");
        assert_eq!(title.as_deref(), Some("Field notes"));
        assert!(text.contains("Visible lighthouse prose."));
        assert!(
            !text.contains("hidden") && !text.contains("color:red"),
            "{text}"
        );
        assert!(page_text_from_html(Some("application/json"), "{}").is_none());
    }

    #[test]
    fn supplied_non_html_never_enters_the_reader_extractor() {
        assert!(
            article_from_html(
                Some("application/json"),
                r#"{"title":"not HTML","body":"<main>not parsed</main>"}"#,
            )
            .is_none()
        );
    }

    #[test]
    fn supplied_xhtml_uses_the_declared_xml_syntax() {
        let article = article_from_html(
            Some("application/xhtml+xml"),
            r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><title>XML field notes</title></head><body><main><article><h1>XML field notes</h1><p>The first paragraph carries enough prose to be a reader article.</p><p>The second paragraph confirms this is structured XHTML content.</p></article></main></body></html>"#,
        )
        .expect("declared XHTML should produce an article without a sniff marker");
        assert_eq!(article.title.as_deref(), Some("XML field notes"));
    }
}

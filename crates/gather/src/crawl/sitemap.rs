pub fn parse_sitemap(xml: &str) -> Vec<String> {
    let mut urls = Vec::new();
    let mut rest = xml;
    while let Some(open) = rest.find("<loc>") {
        let after = &rest[open + "<loc>".len()..];
        let Some(close) = after.find("</loc>") else {
            break;
        };
        let loc = after[..close].trim();
        if loc.starts_with("http://") || loc.starts_with("https://") {
            urls.push(loc.to_string());
        }
        rest = &after[close + "</loc>".len()..];
    }
    urls
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_loc_urls_from_a_urlset() {
        let xml = r#"<?xml version="1.0"?>
            <urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
              <url><loc>https://s.test/a</loc><lastmod>2026-01-01</lastmod></url>
              <url><loc> https://s.test/b </loc></url>
            </urlset>"#;
        assert_eq!(
            parse_sitemap(xml),
            vec!["https://s.test/a", "https://s.test/b"]
        );
    }

    #[test]
    fn handles_a_sitemapindex_the_same_way() {
        let xml = "<sitemapindex><sitemap><loc>https://s.test/sitemap-1.xml</loc></sitemap></sitemapindex>";
        assert_eq!(parse_sitemap(xml), vec!["https://s.test/sitemap-1.xml"]);
    }

    #[test]
    fn skips_non_http_and_empty() {
        assert!(parse_sitemap("").is_empty());
        assert!(parse_sitemap("<urlset></urlset>").is_empty());
        assert!(parse_sitemap("<url><loc>ftp://s.test/x</loc></url>").is_empty());
        assert!(parse_sitemap("<url><loc></loc></url>").is_empty());
    }
}

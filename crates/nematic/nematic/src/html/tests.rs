use super::*;

fn render(body: &str) -> EngineDocument {
    HtmlFragmentEngine::new()
        .render(
            &EngineInput::new("https://clips.test/article", body).with_content_type("text/html"),
        )
        .expect("render HTML")
}

#[test]
fn lowers_reader_structure_and_links() {
    let doc = render(
        r#"<article lang="en">
                <h1>Reader <em>view</em></h1>
                <p>A <strong>safe</strong> <a href="/source">link</a>.</p>
                <ul><li>one</li><li>two</li></ul>
                <table><tr><th>Name</th><th>Value</th></tr>
                  <tr><td>A</td><td>42</td></tr></table>
                <img src="https://clips.test/image.png" alt="diagram">
            </article>"#,
    );

    assert_eq!(doc.title.as_deref(), Some("Reader view"));
    assert_eq!(doc.outgoing_links(), vec!["/source"]);
    assert!(matches!(doc.blocks[0], Block::Heading { level: 1, .. }));
    assert!(
        doc.blocks
            .iter()
            .any(|block| matches!(block, Block::List { items, .. } if items.len() == 2))
    );
    assert!(doc.blocks.iter().any(|block| matches!(block, Block::Table { header, rows, .. } if header.len() == 2 && rows.len() == 1)));
    assert!(
        doc.blocks
            .iter()
            .any(|block| matches!(block, Block::Image { alt, .. } if alt == "diagram"))
    );
}

#[test]
fn strips_active_elements_handlers_styles_and_unsafe_urls() {
    let doc = render(
        r#"<h1 onclick="steal()" style="display:none">Visible</h1>
                <script>SECRET_SCRIPT()</script>
                <style>.steal { background: url(secret) }</style>
                <iframe srcdoc="<p>SECRET_FRAME</p>"></iframe>
                <form><input value="SECRET_FORM"><button>SECRET_BUTTON</button></form>
                <p><a href="javascript:SECRET_LINK()">keep this text</a></p>
                <img src="data:text/html,SECRET_IMAGE" alt="unsafe">"#,
    );
    let flattened = format!("{doc:?}");

    assert!(flattened.contains("Visible"));
    assert!(flattened.contains("keep this text"));
    for forbidden in [
        "SECRET_SCRIPT",
        "SECRET_FRAME",
        "SECRET_FORM",
        "SECRET_BUTTON",
        "SECRET_LINK",
        "SECRET_IMAGE",
        "display:none",
        "background:",
        "onclick",
    ] {
        assert!(
            !flattened.contains(forbidden),
            "{forbidden} survived: {flattened}"
        );
    }
    assert_eq!(doc.outgoing_links(), Vec::<&str>::new());
    assert!(!doc.diagnostics.is_empty());
}

#[test]
fn a_space_between_inline_elements_is_kept_once() {
    for body in [
        "<p><b>one</b> <i>two</i></p>",
        "<p><b>one </b><i>two</i></p>",
        "<p><b>one</b><i> two</i></p>",
        "<p>\n<b> one </b>\n<i> two </i>\n</p>",
        r#"<p><a href="/a">one </a>two</p>"#,
        "<p><a>one </a> <code>two</code></p>",
        "<p>one <script>1</script> two</p>",
        "<b>one</b> <i>two</i>",
    ] {
        let doc = render(body);
        let [Block::Paragraph { spans }] = doc.blocks.as_slice() else {
            panic!("{body}: {:?}", doc.blocks);
        };
        assert_eq!(inline_text(spans), "one two", "{body}");
    }
}

#[test]
fn space_around_blocks_adds_no_paragraph() {
    let doc = render("<div>\n<p> one </p>\n<b> </b>\n<p>two</p>\n</div>");
    let texts: Vec<String> = doc
        .blocks
        .iter()
        .map(|block| match block {
            Block::Paragraph { spans } => inline_text(spans),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(texts, ["one", "two"]);
}

#[test]
fn each_removed_construct_is_counted_once() {
    for (body, removed) in [
        (r#"<div><b style="color:red" onclick="x()">a</b></div>"#, 2),
        (r#"<div style="color:red"><p onclick="x()">a</p></div>"#, 2),
        (r#"<p><em><b style="color:red">a</b></em></p>"#, 1),
        (
            "<div><script>1</script>a<p><script>2</script>b</p></div>",
            2,
        ),
    ] {
        let doc = render(body);
        let [DocumentDiagnostic::DegradedRendering(told)] = doc.diagnostics.as_slice() else {
            panic!("{body}: {:?}", doc.diagnostics);
        };
        assert!(
            told.starts_with(&format!("removed {removed} ")),
            "{body}: {told}"
        );
    }
}

fn nested(tags: &str, times: usize) -> String {
    format!("{}deepest", tags.repeat(times))
}

fn render_on_a_1_mib_stack(body: String) -> EngineDocument {
    std::thread::Builder::new()
        .stack_size(1024 * 1024)
        .spawn(move || render(&body))
        .expect("start a thread with a 1 MiB stack")
        .join()
        .expect("render on a 1 MiB stack")
}

fn keeps_the_deepest_text(doc: &EngineDocument) -> bool {
    let mut pending = doc.walk_inline_spans();
    while let Some(span) = pending.pop() {
        match span {
            InlineSpan::Text(text) if text == "deepest" => return true,
            InlineSpan::Emphasis(spans) => pending.extend(spans),
            _ => {},
        }
    }
    false
}

fn assert_flattened(doc: &EngineDocument) {
    assert!(keeps_the_deepest_text(doc));
    assert_eq!(
        doc.diagnostics,
        [DocumentDiagnostic::DegradedRendering(
            "flattened HTML nested more than 512 levels deep to plain text".into()
        )]
    );
}

#[test]
fn deeply_nested_divs_are_flattened_to_text() {
    assert_flattened(&render_on_a_1_mib_stack(nested("<div>", 6_000)));
}

#[test]
fn deeply_nested_quotes_are_flattened_to_text() {
    assert_flattened(&render_on_a_1_mib_stack(nested("<blockquote>", 6_000)));
}

#[test]
fn deeply_nested_emphasis_is_flattened_to_text() {
    assert_flattened(&render_on_a_1_mib_stack(nested("<em>", 20_000)));
}

#[test]
fn nesting_up_to_the_limit_is_kept_on_a_1_mib_stack() {
    for (tags, times) in [
        ("<div>", 512),
        ("<blockquote>", 512),
        ("<ul><li>", 256),
        ("<em>", 512),
        ("<span>", 512),
    ] {
        let doc = render_on_a_1_mib_stack(nested(tags, times));
        assert!(keeps_the_deepest_text(&doc), "{tags}");
        assert!(doc.diagnostics.is_empty(), "{tags}: {:?}", doc.diagnostics);
    }
}

#[test]
fn a_quote_past_the_limit_is_text_inside_the_last_one_kept() {
    let doc = render_on_a_1_mib_stack(nested("<blockquote>", 514));
    assert_flattened(&doc);
    let mut blocks = &doc.blocks;
    let mut kept = 0;
    while let [Block::Quote { blocks: inner }] = blocks.as_slice() {
        blocks = inner;
        kept += 1;
    }
    assert_eq!(kept, 512);
    assert!(matches!(blocks.as_slice(), [Block::Paragraph { .. }]));
}

#[test]
fn flattened_text_leaves_out_dropped_elements() {
    let form = "<form><button>SECRET_BUTTON</button></form><script>SECRET_SCRIPT()</script>";
    assert_flattened(&render_on_a_1_mib_stack(format!(
        "{}{form}deepest",
        "<div>".repeat(600)
    )));
}

#[test]
fn flattened_text_keeps_words_of_separate_blocks_apart() {
    let doc = render_on_a_1_mib_stack(format!(
        "{}<p>one</p>two<br>thr<b>ee</b><table><tr><td>four</td><td>five</td></tr></table>",
        "<div>".repeat(600)
    ));
    assert!(matches!(
        doc.walk_inline_spans().as_slice(),
        [InlineSpan::Text(text)] if text == "one two three four five"
    ));
}

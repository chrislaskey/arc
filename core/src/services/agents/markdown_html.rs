//! GitHub flavored Markdown as HTML, with raw HTML in the text left out,
//! so the result is safe to show on a page. For agents' messages, and
//! for a changed Markdown file on the Code page, its added blocks marked.
//! From Code Reviewer's `app/analysis/markdown_html.rs`.

use std::collections::HashSet;

use comrak::nodes::{AstNode, NodeValue};
use comrak::{Arena, Options, format_html, markdown_to_html, parse_document};

const SOURCEPOS_ATTRIBUTE: &str = " data-sourcepos=\"";

/// The attribute put on an HTML block that holds added lines. The page
/// styles it.
pub const ADDED_ATTRIBUTE: &str = " data-added=\"\"";

fn markdown_options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.table = true;
    options.extension.strikethrough = true;
    options.extension.tasklist = true;
    options.extension.autolink = true;
    options.extension.footnotes = true;
    options.extension.alerts = true;
    options.render.gfm_quirks = true;
    options
}

/// The Markdown as HTML. Raw HTML is left out.
pub fn render_markdown_html(markdown: &str) -> String {
    markdown_to_html(markdown, &markdown_options())
}

/// The Markdown as HTML, each link's address replaced by what
/// `rewrite_link` gives for it. Raw HTML is left out.
pub fn render_markdown_html_with_links(
    markdown: &str,
    rewrite_link: impl Fn(&str) -> String + std::panic::RefUnwindSafe + Send + Sync + 'static,
) -> String {
    let mut options = markdown_options();
    options.extension.link_url_rewriter = Some(std::sync::Arc::new(rewrite_link));
    markdown_to_html(markdown, &options)
}

/// The Markdown as HTML, the blocks that hold added lines marked with
/// [`ADDED_ATTRIBUTE`]. `added_lines` are 1-based line numbers of
/// `markdown`. Raw HTML is left out.
///
/// A block made only of added lines is marked as a whole. A block that
/// mixes added and existing lines is not marked itself; the blocks
/// inside it are judged on their own. A block with no blocks inside is
/// marked when any of its lines is added.
pub fn render_markdown_html_marking_added_lines(
    markdown: &str,
    added_lines: &HashSet<usize>,
) -> String {
    let mut options = markdown_options();
    options.render.sourcepos = true;

    let arena = Arena::new();
    let root = parse_document(&arena, markdown, &options);
    let mut marked_positions = HashSet::new();
    collect_added_block_positions(root, added_lines, &mut marked_positions);

    let mut html = String::new();
    // Writing into a String cannot fail.
    if format_html(root, &options, &mut html).is_err() {
        html.clear();
    }
    replace_sourcepos_attributes(&html, &mut marked_positions)
}

fn collect_added_block_positions<'a>(
    parent: &'a AstNode<'a>,
    added_lines: &HashSet<usize>,
    marked_positions: &mut HashSet<String>,
) {
    for node in parent.children() {
        let (is_block, start_line, end_line) = {
            let data = node.data();
            (
                data.value.block(),
                data.sourcepos.start.line,
                data.sourcepos.end.line,
            )
        };
        if !is_block {
            continue;
        }
        let mut lines = start_line..=end_line;
        let all_added = lines.clone().all(|line| added_lines.contains(&line));
        let any_added = lines.any(|line| added_lines.contains(&line));
        let holds_blocks = node.children().any(|child| child.data().value.block());

        if holds_blocks && !all_added {
            collect_added_block_positions(node, added_lines, marked_positions);
        } else if any_added {
            let rendered = block_rendered_as_tag(node);
            marked_positions.insert(rendered.data().sourcepos.to_string());
        }
    }
}

/// A paragraph in a tight list has no tag of its own, so its list item
/// carries the mark.
fn block_rendered_as_tag<'a>(node: &'a AstNode<'a>) -> &'a AstNode<'a> {
    let is_paragraph = matches!(node.data().value, NodeValue::Paragraph);
    let in_tight_list = node
        .parent()
        .and_then(|item| item.parent())
        .is_some_and(|list| match list.data().value {
            NodeValue::List(list) => list.tight,
            _ => false,
        });
    match node.parent() {
        Some(item) if is_paragraph && in_tight_list => item,
        _ => node,
    }
}

/// Each `data-sourcepos` attribute becomes [`ADDED_ATTRIBUTE`] when its
/// position was marked, and is dropped otherwise. A position is used
/// once, on the outermost tag.
fn replace_sourcepos_attributes(html: &str, marked_positions: &mut HashSet<String>) -> String {
    let mut output = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find(SOURCEPOS_ATTRIBUTE) {
        output.push_str(&rest[..start]);
        let value_start = start + SOURCEPOS_ATTRIBUTE.len();
        let Some(value_length) = rest[value_start..].find('"') else {
            break;
        };
        let position = &rest[value_start..value_start + value_length];
        if marked_positions.remove(position) {
            output.push_str(ADDED_ATTRIBUTE);
        }
        rest = &rest[value_start + value_length + 1..];
    }
    output.push_str(rest);
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_html_renders_and_leaves_out_raw_html() {
        assert_eq!(
            render_markdown_html("Fix the **bug**"),
            "<p>Fix the <strong>bug</strong></p>\n"
        );
        let html = render_markdown_html("<script>alert(1)</script>\n\n~~old~~");
        assert!(!html.contains("<script>"), "{html}");
        assert!(html.contains("<del>old</del>"), "{html}");
    }

    #[test]
    fn markdown_html_marks_nothing_without_added_lines() {
        let html = render_markdown_html_marking_added_lines("# Title\n\n- one\n", &HashSet::new());
        assert!(!html.contains("data-added"), "{html}");
        assert!(!html.contains("data-sourcepos"), "{html}");
    }

    #[test]
    fn markdown_html_marks_a_block_of_added_lines_as_a_whole() {
        let markdown = "# Title\n\n- one\n- two\n\nAfter *all*.\n";
        let html = render_markdown_html_marking_added_lines(markdown, &HashSet::from([3, 4, 5, 6]));
        assert!(html.contains("<h1>Title</h1>"), "{html}");
        assert!(html.contains("<ul data-added=\"\">"), "{html}");
        assert!(
            html.contains("<p data-added=\"\">After <em>all</em>.</p>"),
            "{html}"
        );
        assert!(!html.contains("<li data-added"), "{html}");
        assert!(!html.contains("data-sourcepos"), "{html}");
    }

    #[test]
    fn markdown_html_marks_an_added_item_in_a_tight_list_alone() {
        let html = render_markdown_html_marking_added_lines(
            "- one\n- two\n- three\n",
            &HashSet::from([2]),
        );
        assert_eq!(html.matches("data-added").count(), 1, "{html}");
        assert!(html.contains("<li data-added=\"\">two</li>"), "{html}");
    }

    #[test]
    fn markdown_html_marks_an_added_table_row() {
        let markdown = "| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |\n";
        let html = render_markdown_html_marking_added_lines(markdown, &HashSet::from([4]));
        assert_eq!(html.matches("data-added").count(), 1, "{html}");
        assert!(html.contains("<tr data-added=\"\">"), "{html}");
    }

    #[test]
    fn markdown_html_marking_leaves_out_raw_html() {
        let html = render_markdown_html_marking_added_lines(
            "<script>alert(1)</script>\n\n[x](javascript:alert(1))\n",
            &HashSet::from([1, 3]),
        );
        assert!(!html.contains("<script"), "{html}");
        assert!(!html.contains("javascript:"), "{html}");
    }
}

//! GitHub flavored Markdown as HTML, with raw HTML in the text left out,
//! so the result is safe to show on a page. For agents' messages. From
//! Code Reviewer's `app/analysis/markdown_html.rs`, without its marking
//! of added lines.

use comrak::{Options, markdown_to_html};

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
}

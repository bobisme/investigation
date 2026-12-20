//! Inert Markdown to HTML for the web bundle (bn-3jki). Pure.
//!
//! The text is parsed with `pulldown-cmark` and every event is written by
//! hand, so nothing the text holds reaches the page as markup:
//!
//! - All text, code and attribute values are escaped. Raw HTML, inline or
//!   in a block, is shown as escaped text.
//! - A link keeps its target only when [`Links`] resolves it: an anchor in
//!   the bundle, a file the bundle holds, or an `https://` address where the
//!   caller allows one. Any other link shows its text alone.
//! - An image shows its alternative text; the page loads nothing.
//! - A code span that is a record ID the bundle shows becomes a link to its
//!   record, so `` `obs-ies` `` in a report opens that observation; one
//!   that names a file of the bundle links to the file.
//!
//! Tables, strikethrough and Obsidian wikilinks (`[[path|label]]`, as the
//! review notes write them) are parsed; a callout's `[!kind]` marker is
//! dropped and its title kept in bold, and a block anchor (` ^name` at the
//! end of a line) becomes an empty element with an `id`.

use std::fmt::Write as _;

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// How the page resolves the targets a text names.
pub(super) trait Links {
    /// The `href` of a wikilink target such as `Cases/case-x/Overview` or
    /// `Cases/case-x/Hypotheses/hyp-1#^excerpt-1`.
    fn wiki(&self, target: &str) -> Option<String>;
    /// The `href` of an ordinary link destination.
    fn link(&self, destination: &str) -> Option<String>;
    /// The `href` of a code span that names a record ID or a file of the
    /// bundle.
    fn record(&self, code: &str) -> Option<String>;
    /// The `id` attribute of a block anchor of the current section.
    fn block(&self, anchor: &str) -> Option<String>;
    /// Whether this inline code span names a checked observation in the
    /// live report. Export links and generated chart links stay ordinary.
    fn report_citation(&self, _code: &str) -> bool {
        false
    }
}

/// `text` with `&`, `<`, `>` and both quote marks escaped, for element text
/// and attribute values alike.
pub(super) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// An `https://` address with no space, control character or quote mark,
/// which an authored link may keep; anything else is refused.
pub(super) fn https(destination: &str) -> Option<String> {
    let rest = destination.strip_prefix("https://")?;
    (!rest.is_empty()
        && destination.len() <= 2048
        && !destination.chars().any(|c| {
            c.is_whitespace() || c.is_control() || matches!(c, '"' | '\'' | '<' | '>' | '\\' | '`')
        }))
    .then(|| destination.to_owned())
}

/// Render `markdown` as HTML. Headings move down by `shift` levels (at most
/// to `h6`), so a note's title sits under the page's own.
pub(super) fn render(markdown: &str, links: &dyn Links, shift: usize) -> String {
    report(markdown, links, shift, None)
}

/// Only report bodies opt into figures. Evidence excerpts and record notes
/// keep every code fence verbatim.
pub(super) fn report(
    markdown: &str,
    links: &dyn Links,
    shift: usize,
    charts: Option<&super::chart::Evidence<'_>>,
) -> String {
    let mut chart: Option<String> = None;
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_WIKILINKS);
    let mut out = String::new();
    // Whether each open link was kept (true) or shows its text alone.
    let mut open_links: Vec<bool> = Vec::new();
    let mut in_head = false;
    let mut in_code = false;
    let mut in_image = 0usize;
    let (formatted, offsets) = callouts(markdown);
    let mut ordinal = 0;
    let newlines = std::cell::OnceCell::new();
    for (event, span) in Parser::new_ext(&formatted, options).into_offset_iter() {
        match event {
            Event::Start(tag) => match tag {
                Tag::Paragraph => out.push_str("<p>"),
                Tag::Heading { level, .. } => {
                    let _ = write!(out, "<h{}>", heading(level, shift));
                }
                Tag::BlockQuote(_) => {
                    out.push_str("<blockquote>\n");
                }
                Tag::CodeBlock(pulldown_cmark::CodeBlockKind::Fenced(info))
                    if info.as_ref() == "chart" && charts.is_some() =>
                {
                    chart = Some(String::new());
                }
                Tag::CodeBlock(_) => {
                    out.push_str("<pre><code>");
                    in_code = true;
                }
                Tag::HtmlBlock => {
                    out.push_str("<pre class=\"html\">");
                    in_code = true;
                }
                Tag::List(Some(1)) => out.push_str("<ol>\n"),
                Tag::List(Some(start)) => {
                    let _ = writeln!(out, "<ol start=\"{start}\">");
                }
                Tag::List(None) => out.push_str("<ul>\n"),
                Tag::Item => out.push_str("<li>"),
                Tag::Table(_) => out.push_str("<table>\n"),
                Tag::TableHead => {
                    out.push_str("<thead><tr>");
                    in_head = true;
                }
                Tag::TableRow => out.push_str("<tr>"),
                Tag::TableCell => out.push_str(if in_head { "<th>" } else { "<td>" }),
                Tag::Emphasis => out.push_str("<em>"),
                Tag::Strong => out.push_str("<strong>"),
                Tag::Strikethrough => out.push_str("<del>"),
                Tag::Link {
                    link_type,
                    dest_url,
                    ..
                } => {
                    let href = if matches!(link_type, pulldown_cmark::LinkType::WikiLink { .. }) {
                        // In a table cell the label's pipe is escaped, and
                        // the escape stays on the target.
                        links.wiki(dest_url.trim_end_matches('\\'))
                    } else {
                        links.link(&dest_url)
                    };
                    if let Some(href) = href {
                        let _ = write!(out, "<a href=\"{}\">", escape(&href));
                        open_links.push(true);
                    } else {
                        open_links.push(false);
                    }
                }
                Tag::Image { .. } => in_image += 1,
                _ => {}
            },
            Event::End(tag) => match tag {
                TagEnd::Paragraph => out.push_str("</p>\n"),
                TagEnd::Heading(level) => {
                    let _ = writeln!(out, "</h{}>", heading(level, shift));
                }
                TagEnd::BlockQuote(_) => {
                    out.push_str("</blockquote>\n");
                }
                TagEnd::CodeBlock if chart.is_some() => {
                    let body = chart.take().unwrap();
                    match super::chart::Chart::parse(&body, charts) {
                        Ok(figure) => out.push_str(&figure.html(links)),
                        Err(problem) => {
                            let _ = writeln!(
                                out,
                                "<p>Figure unavailable. {}</p><pre><code>{}</code></pre>",
                                escape(problem),
                                escape(&body)
                            );
                        }
                    }
                }
                TagEnd::CodeBlock => {
                    out.push_str("</code></pre>\n");
                    in_code = false;
                }
                TagEnd::HtmlBlock => {
                    out.push_str("</pre>\n");
                    in_code = false;
                }
                TagEnd::List(true) => out.push_str("</ol>\n"),
                TagEnd::List(false) => out.push_str("</ul>\n"),
                TagEnd::Item => out.push_str("</li>\n"),
                TagEnd::Table => out.push_str("</tbody>\n</table>\n"),
                TagEnd::TableHead => {
                    out.push_str("</tr></thead>\n<tbody>\n");
                    in_head = false;
                }
                TagEnd::TableRow => out.push_str("</tr>\n"),
                TagEnd::TableCell => out.push_str(if in_head { "</th>" } else { "</td>" }),
                TagEnd::Emphasis => out.push_str("</em>"),
                TagEnd::Strong => out.push_str("</strong>"),
                TagEnd::Strikethrough => out.push_str("</del>"),
                TagEnd::Link => {
                    if open_links.pop() == Some(true) {
                        out.push_str("</a>");
                    }
                }
                TagEnd::Image => in_image = in_image.saturating_sub(1),
                _ => {}
            },
            Event::Text(text) => {
                if let Some(body) = &mut chart {
                    body.push_str(&text);
                } else if in_code {
                    out.push_str(&escape(&text));
                } else {
                    let mut text: &str = &text;
                    let mut anchor = None;
                    if let Some((before, name)) = text.rsplit_once(" ^")
                        && !name.is_empty()
                        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                    {
                        anchor = links.block(name);
                        text = before;
                    }
                    out.push_str(&escape(text));
                    if let Some(id) = anchor {
                        let _ = write!(out, "<span id=\"{}\"></span>", escape(&id));
                    }
                }
            }
            Event::Code(code) => match links
                .record(&code)
                .filter(|_| in_image == 0 && !open_links.contains(&true))
            {
                Some(href) => {
                    let _ = write!(out, "<a href=\"{}\"", escape(&href));
                    if open_links.is_empty() && links.report_citation(&code) {
                        let start = original_offset(&offsets, span.start);
                        let end = original_offset(&offsets, span.end);
                        let newlines = newlines.get_or_init(|| {
                            markdown
                                .match_indices('\n')
                                .map(|(at, _)| at)
                                .collect::<Vec<_>>()
                        });
                        let line = newlines.partition_point(|&at| at < start) + 1;
                        ordinal += 1;
                        let _ = write!(
                            out,
                            " data-report-cite=\"{ordinal}\" data-start=\"{start}\" data-end=\"{end}\" data-line=\"{line}\""
                        );
                    }
                    let _ = write!(out, "><code>{}</code></a>", escape(&code));
                }
                None => {
                    let _ = write!(out, "<code>{}</code>", escape(&code));
                }
            },
            Event::Html(html) | Event::InlineHtml(html) => out.push_str(&escape(&html)),
            Event::SoftBreak => out.push('\n'),
            Event::HardBreak => out.push_str("<br>\n"),
            Event::Rule => out.push_str("<hr>\n"),
            Event::FootnoteReference(text) | Event::InlineMath(text) | Event::DisplayMath(text) => {
                out.push_str(&escape(&text))
            }
            Event::TaskListMarker(done) => out.push_str(if done { "[x] " } else { "[ ] " }),
        }
    }
    out
}

/// `markdown` with each callout marker line (`> [!warning] Title`) made a
/// bold title (`> **Title**`), or an empty quote line when it has none.
fn callouts(markdown: &str) -> (String, Vec<(usize, usize)>) {
    let mut out = String::with_capacity(markdown.len());
    // Only rewritten callout lines change offsets. Code in a callout title
    // is copied verbatim, as is every byte from the next line onward.
    let mut offsets = vec![(0, 0)];
    let mut source = 0;
    for line in markdown.split_inclusive('\n') {
        let content = line.trim_end_matches('\n');
        let start = content
            .find(|c: char| c != '>' && c != ' ')
            .unwrap_or(content.len());
        let (prefix, rest) = content.split_at(start);
        let marker = prefix
            .contains('>')
            .then(|| rest.strip_prefix("[!"))
            .flatten()
            .and_then(|rest| rest.split_once(']'))
            .filter(|(kind, _)| {
                !kind.is_empty() && kind.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            });
        match marker {
            Some((_, title)) if !title.trim().is_empty() => {
                out.push_str(prefix);
                out.push_str("**");
                let title_start = content.len() - title.trim_start().len();
                offsets.push((out.len(), source + title_start));
                out.push_str(title.trim());
                out.push_str("**");
            }
            Some(_) => out.push_str(prefix.trim_end()),
            None => out.push_str(content),
        }
        if line.ends_with('\n') {
            out.push('\n');
        }
        source += line.len();
        if marker.is_some() {
            offsets.push((out.len(), source));
        }
    }
    (out, offsets)
}

fn original_offset(offsets: &[(usize, usize)], at: usize) -> usize {
    let (formatted, original) = offsets[offsets.partition_point(|&(start, _)| start <= at) - 1];
    original + (at - formatted)
}

fn heading(level: HeadingLevel, shift: usize) -> usize {
    (level as usize + shift).min(6)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixed;

    impl Links for Fixed {
        fn wiki(&self, target: &str) -> Option<String> {
            target
                .rsplit('/')
                .next()
                .filter(|last| last.starts_with("obs-"))
                .map(|last| format!("#{last}"))
        }
        fn link(&self, destination: &str) -> Option<String> {
            https(destination)
                .or_else(|| destination.starts_with('#').then(|| destination.to_owned()))
        }
        fn record(&self, id: &str) -> Option<String> {
            (id == "obs-ies").then(|| "case/index.html#obs-ies".to_owned())
        }
        fn block(&self, anchor: &str) -> Option<String> {
            Some(format!("obs-ies--{anchor}"))
        }
    }

    #[test]
    fn authored_markup_stays_text_and_only_safe_links_are_kept() {
        let html = render(
            "# Title <b>x</b>\n\nSee `obs-ies` and `obs-zzz`. <script>alert(1)</script>\n\n\
             <div onclick=\"x\">block</div>\n\n[a](javascript:alert(1)) [b](http://example.com) \
             [c](https://example.com/x?a=1&b=2) [d](#warnings) ![img](https://example.com/i.png)\n",
            &Fixed,
            1,
        );
        assert!(
            html.contains("<h2>Title &lt;b&gt;x&lt;/b&gt;</h2>"),
            "{html}"
        );
        assert!(
            html.contains("<a href=\"case/index.html#obs-ies\"><code>obs-ies</code></a>"),
            "{html}"
        );
        assert!(html.contains("<code>obs-zzz</code>"), "{html}");
        assert!(html.contains("&lt;script&gt;"), "{html}");
        assert!(html.contains("&lt;div onclick="), "{html}");
        assert!(!html.contains("javascript"), "{html}");
        assert!(!html.contains("http://"), "{html}");
        assert!(
            html.contains("<a href=\"https://example.com/x?a=1&amp;b=2\">c</a>"),
            "{html}"
        );
        assert!(html.contains("<a href=\"#warnings\">d</a>"), "{html}");
        assert!(!html.contains("<img"), "{html}");
        assert!(html.contains("img"), "{html}");
    }

    #[test]
    fn notes_keep_tables_wikilinks_callouts_and_block_anchors() {
        let html = render(
            "> [!warning] Stale review\n> It no longer covers.\n\n| Basis | Value |\n|---|---|\n\
             | Evidence | [[Cases/c/Observations/obs-ies\\|Measured]] |\n\n- [[Cases/c/Sources/src-1|A source]]\n\n\
             The quote ^excerpt-1\n",
            &Fixed,
            0,
        );
        assert!(html.contains("<strong>Stale review</strong>"), "{html}");
        assert!(!html.contains("[!warning]"), "{html}");
        assert!(
            html.contains("<td><a href=\"#obs-ies\">Measured</a></td>"),
            "{html}"
        );
        assert!(html.contains("<li>A source</li>"), "{html}");
        assert!(
            html.contains("The quote<span id=\"obs-ies--excerpt-1\"></span>"),
            "{html}"
        );
    }
}

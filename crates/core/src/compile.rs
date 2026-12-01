//! Compile: the manuscript as one document.
//!
//! Items go in binder order. A folder's title becomes a heading (deeper
//! folders, smaller headings); between text documents of the same folder
//! comes a scene separator. Texts are light Markdown: `#` headings,
//! `**bold**` and `*italic*`; each line is a paragraph.

use serde::{Deserialize, Serialize};

use crate::model::{Kind, Project};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    #[default]
    Markdown,
    Html,
    Text,
}

impl Format {
    pub const ALL: [Format; 3] = [Format::Markdown, Format::Html, Format::Text];

    pub fn extension(self) -> &'static str {
        match self {
            Format::Markdown => "md",
            Format::Html => "html",
            Format::Text => "txt",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Format::Markdown => "Markdown",
            Format::Html => "Web page (HTML)",
            Format::Text => "Plain text",
        }
    }

    pub fn parse(s: &str) -> Option<Format> {
        match s.to_ascii_lowercase().as_str() {
            "md" | "markdown" => Some(Format::Markdown),
            "html" | "htm" => Some(Format::Html),
            "txt" | "text" => Some(Format::Text),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub format: Format,
    /// The project's title and author first.
    pub title_page: bool,
    /// Folder titles as headings.
    pub folder_titles: bool,
    /// Text document titles as headings too.
    pub document_titles: bool,
    /// Between text documents of the same folder.
    pub separator: String,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            format: Format::Markdown,
            title_page: true,
            folder_titles: true,
            document_titles: false,
            separator: "* * *".to_string(),
        }
    }
}

/// One block of the compiled manuscript.
enum Block {
    Title { title: String, author: String },
    Heading { level: usize, text: String },
    Separator(String),
    Body(String),
}

fn blocks(project: &Project, options: &Options) -> Vec<Block> {
    let mut out = Vec::new();
    if options.title_page {
        out.push(Block::Title {
            title: project.title.clone(),
            author: project.author.clone(),
        });
    }
    // Whether the previous item was a text document with text, to put a
    // separator between two of them.
    let mut after_text = false;
    for (id, depth) in project.compile_order() {
        let n = &project.nodes[&id];
        let heading = match n.kind {
            Kind::Folder => options.folder_titles,
            Kind::Text => options.document_titles,
        };
        if heading {
            out.push(Block::Heading {
                level: (depth + 1).min(6),
                text: n.title.clone(),
            });
            after_text = false;
        } else if n.kind == Kind::Folder {
            after_text = false;
        }
        let body = n.text.trim();
        if body.is_empty() {
            continue;
        }
        if n.kind == Kind::Text && after_text && !options.separator.trim().is_empty() {
            out.push(Block::Separator(options.separator.trim().to_string()));
        }
        out.push(Block::Body(body.to_string()));
        after_text = n.kind == Kind::Text;
    }
    out
}

/// The compiled manuscript.
pub fn compile(project: &Project, options: &Options) -> String {
    let blocks = blocks(project, options);
    match options.format {
        Format::Markdown => markdown(&blocks),
        Format::Text => plain(&blocks),
        Format::Html => html(project, &blocks),
    }
}

fn markdown(blocks: &[Block]) -> String {
    let mut out = String::new();
    for b in blocks {
        match b {
            Block::Title { title, author } => {
                out.push_str(&format!("# {title}\n\n"));
                if !author.is_empty() {
                    out.push_str(&format!("*{author}*\n\n"));
                }
            }
            Block::Heading { level, text } => {
                out.push_str(&format!("{} {text}\n\n", "#".repeat(*level + 1)));
            }
            Block::Separator(s) => out.push_str(&format!("{s}\n\n")),
            Block::Body(text) => {
                // A blank line between paragraphs, as Markdown wants.
                for line in text.lines().filter(|l| !l.trim().is_empty()) {
                    out.push_str(line.trim_end());
                    out.push_str("\n\n");
                }
            }
        }
    }
    out.trim_end().to_string() + "\n"
}

fn plain(blocks: &[Block]) -> String {
    let mut out = String::new();
    for b in blocks {
        match b {
            Block::Title { title, author } => {
                out.push_str(&format!("{}\n", title.to_uppercase()));
                if !author.is_empty() {
                    out.push_str(&format!("{author}\n"));
                }
                out.push('\n');
            }
            Block::Heading { text, .. } => out.push_str(&format!("{text}\n\n")),
            Block::Separator(s) => out.push_str(&format!("{s}\n\n")),
            Block::Body(text) => {
                for line in text.lines().filter(|l| !l.trim().is_empty()) {
                    out.push_str(&strip_inline(line.trim_start_matches('#').trim()));
                    out.push_str("\n\n");
                }
            }
        }
    }
    out.trim_end().to_string() + "\n"
}

fn html(project: &Project, blocks: &[Block]) -> String {
    let mut body = String::new();
    for b in blocks {
        match b {
            Block::Title { title, author } => {
                body.push_str(&format!(
                    "<header class=\"title\"><h1>{}</h1>",
                    escape(title)
                ));
                if !author.is_empty() {
                    body.push_str(&format!("<p class=\"author\">{}</p>", escape(author)));
                }
                body.push_str("</header>\n");
            }
            Block::Heading { level, text } => {
                let l = (*level + 1).min(6);
                body.push_str(&format!("<h{l}>{}</h{l}>\n", escape(text)));
            }
            Block::Separator(s) => {
                body.push_str(&format!("<p class=\"sep\">{}</p>\n", escape(s)));
            }
            Block::Body(text) => {
                for line in text.lines().filter(|l| !l.trim().is_empty()) {
                    let hashes = line.chars().take_while(|c| *c == '#').count();
                    if (1..=6).contains(&hashes) && line[hashes..].starts_with(' ') {
                        let l = (hashes + 2).min(6);
                        body.push_str(&format!(
                            "<h{l}>{}</h{l}>\n",
                            inline_html(line[hashes..].trim())
                        ));
                    } else {
                        body.push_str(&format!("<p>{}</p>\n", inline_html(line.trim())));
                    }
                }
            }
        }
    }
    format!(
        "<!doctype html>\n<html><head><meta charset=\"utf-8\"><title>{}</title>\n<style>\
body{{font-family:Georgia,'Times New Roman',serif;max-width:36em;margin:3em auto;padding:0 1em;line-height:1.6;color:#222}}\
p{{margin:0;text-indent:1.5em}}h2+p,h3+p,.sep+p{{text-indent:0}}\
.title{{text-align:center;margin:6em 0}}.author{{font-style:italic;text-indent:0}}\
.sep{{text-align:center;margin:1.5em 0;text-indent:0}}h2{{margin-top:3em;text-align:center}}\
</style></head>\n<body>\n{body}</body></html>\n",
        escape(&project.title)
    )
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Spans of `**bold**` and `*italic*` (or `_italic_`) in a line, as
/// (start, end, marker length, bold) in bytes, the markers included.
pub fn emphasis_spans(line: &str) -> Vec<(usize, usize, usize, bool)> {
    let mut spans = Vec::new();
    let b = line.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == b'*' || c == b'_' {
            let double = i + 1 < b.len() && b[i + 1] == c;
            let m = if double { 2 } else { 1 };
            let open_end = i + m;
            // The text right after the marker isn't a space.
            if open_end < b.len() && b[open_end] != b' ' {
                let close = if double {
                    line[open_end..]
                        .find(if c == b'*' { "**" } else { "__" })
                        .map(|p| p + open_end)
                } else {
                    line[open_end..].find(c as char).map(|p| p + open_end)
                };
                if let Some(close) = close
                    && close > open_end
                    && b[close - 1] != b' '
                {
                    spans.push((i, close + m, m, double));
                    i = close + m;
                    continue;
                }
            }
            i += m;
        } else {
            i += 1;
        }
    }
    spans
}

fn strip_inline(line: &str) -> String {
    let mut out = String::new();
    let mut at = 0;
    for (s, e, m, _) in emphasis_spans(line) {
        out.push_str(&line[at..s]);
        out.push_str(&line[s + m..e - m]);
        at = e;
    }
    out.push_str(&line[at..]);
    out
}

fn inline_html(line: &str) -> String {
    let mut out = String::new();
    let mut at = 0;
    for (s, e, m, bold) in emphasis_spans(line) {
        out.push_str(&escape(&line[at..s]));
        let tag = if bold { "strong" } else { "em" };
        out.push_str(&format!("<{tag}>{}</{tag}>", escape(&line[s + m..e - m])));
        at = e;
    }
    out.push_str(&escape(&line[at..]));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Kind;

    fn project() -> Project {
        let mut p = Project::new("Book");
        p.author = "A. Writer".into();
        let ch = p.add(p.draft, None, Kind::Folder, "Chapter One").unwrap();
        let s1 = p.add(ch, None, Kind::Text, "Scene 1").unwrap();
        let s2 = p.add(ch, None, Kind::Text, "Scene 2").unwrap();
        p.node_mut(s1).unwrap().text = "It was **dark**.".into();
        p.node_mut(s2).unwrap().text = "Then *light* & noise.".into();
        p
    }

    #[test]
    fn scenes_are_separated_and_chapters_titled() {
        let md = compile(&project(), &Options::default());
        let chapter = md.find("## Chapter One").unwrap();
        let sep = md.find("* * *").unwrap();
        assert!(chapter < sep);
        assert!(sep < md.find("Then").unwrap());
        assert!(md.find("It was").unwrap() < sep);
    }

    #[test]
    fn html_escapes_and_formats() {
        let opts = Options {
            format: Format::Html,
            ..Options::default()
        };
        let html = compile(&project(), &opts);
        assert!(html.contains("<strong>dark</strong>"));
        assert!(html.contains("<em>light</em> &amp; noise"));
    }

    #[test]
    fn plain_text_has_no_markers() {
        let opts = Options {
            format: Format::Text,
            ..Options::default()
        };
        let txt = compile(&project(), &opts);
        assert!(txt.contains("It was dark."));
        assert!(!txt.contains("**"));
    }

    #[test]
    fn a_lone_star_is_not_emphasis() {
        assert!(emphasis_spans("5 * 3 = 15").is_empty());
        assert_eq!(emphasis_spans("a *b* c").len(), 1);
    }
}

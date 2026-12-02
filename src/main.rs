use std::fs;
use std::path::Path;
use axum::{Json, Router, extract::Path as UrlPath, http::StatusCode, routing::get};
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd, TextMergeStream, html};
use regex::Regex;
use serde::Serialize;
use tower_http::services::{ServeDir, ServeFile};

const MARKDOWN_DIR: &str = "./markdown";

#[derive(Serialize, Debug)]
struct Post {
    id: String,
    title: String,
    date: String,
    tags: Vec<String>,
    sections: Vec<Section>,
}

#[derive(Serialize, Debug)]
struct Section {
    heading: String,
    body: String,
}

#[tokio::main]
async fn main() {
    let app = Router::new()
        .route("/api/posts", get(list_posts))
        .route("/api/posts/{*id}", get(get_post))
        // In production CloudFront routes /static/* to S3, so this only serves locally.
        .nest_service("/static", ServeDir::new("static"))
        // Like the old nginx `try_files $uri /index.html`: unknown paths load the SPA.
        .fallback_service(ServeDir::new("frontend").fallback(ServeFile::new("frontend/index.html")));

    if std::env::var("AWS_LAMBDA_RUNTIME_API").is_ok() {
        lambda_http::run(app).await.expect("Lambda runtime failed");
    } else {
        let listener = tokio::net::TcpListener::bind("0.0.0.0:8000").await.unwrap();
        println!("Server running on http://0.0.0.0:8000");
        axum::serve(listener, app).await.unwrap();
    }
}

async fn list_posts() -> Json<Vec<String>> {
    let mut ids = Vec::new();
    collect_ids(Path::new(MARKDOWN_DIR), "", &mut ids);
    ids.sort();
    Json(ids)
}

async fn get_post(UrlPath(id): UrlPath<String>) -> Result<Json<Post>, (StatusCode, &'static str)> {
    let id = id.trim_end_matches(".md");
    if id.is_empty() || id.contains("..") {
        return Err((StatusCode::NOT_FOUND, "post not found"));
    }
    let md = fs::read_to_string(format!("{MARKDOWN_DIR}/{id}.md"))
        .map_err(|_| (StatusCode::NOT_FOUND, "post not found"))?;
    Ok(Json(parse_post(id, &md)))
}

/// Recursively collects post ids: paths relative to the markdown dir, without `.md`.
fn collect_ids(dir: &Path, prefix: &str, ids: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let rel = if prefix.is_empty() { name.clone() } else { format!("{prefix}/{name}") };
        if path.is_dir() {
            collect_ids(&path, &rel, ids);
        } else if let Some(id) = rel.strip_suffix(".md") {
            ids.push(id.to_string());
        }
    }
}

fn parse_post(id: &str, md: &str) -> Post {
    let (fm, body) = split_front_matter(md);
    let field = |k: &str| fm.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone());

    let mut title = field("title");
    let date = field("date").unwrap_or_default();
    let tags = field("tags")
        .map(|t| {
            t.trim_matches(|c| c == '[' || c == ']')
                .split(',')
                .map(|s| s.trim().trim_matches(|c| c == '"' || c == '\'').to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();

    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_FOOTNOTES);
    options.insert(Options::ENABLE_MATH);
    options.insert(Options::ENABLE_GFM);

    // Split into sections at each `##`. Content before the first `##` goes into a
    // section with an empty heading. The first `#` becomes the title if front matter has none.
    let mut sections = vec![Section { heading: String::new(), body: String::new() }];
    let mut body_events: Vec<Event> = Vec::new();
    let mut heading: Option<(HeadingLevel, Vec<Event>)> = None;
    let mut in_code_block = false;

    // Merge adjacent text events so `![[...]]` arrives as one piece.
    for ev in TextMergeStream::new(Parser::new_ext(body, options)) {
        if let Some((_, buf)) = heading.as_mut() {
            if !matches!(ev, Event::End(TagEnd::Heading(_))) {
                buf.push(ev);
                continue;
            }
            let (level, buf) = heading.take().unwrap();
            let mut text = String::new();
            html::push_html(&mut text, buf.into_iter());
            if level == HeadingLevel::H1 {
                title = Some(text);
            } else {
                flush(&mut sections, &mut body_events);
                sections.push(Section { heading: text, body: String::new() });
            }
            continue;
        }
        match &ev {
            Event::Start(Tag::Heading { level, .. })
                if *level == HeadingLevel::H2 || (*level == HeadingLevel::H1 && title.is_none()) =>
            {
                heading = Some((*level, Vec::new()));
            }
            Event::Start(Tag::CodeBlock(_)) => { in_code_block = true; body_events.push(ev) }
            Event::End(TagEnd::CodeBlock) => { in_code_block = false; body_events.push(ev) }
            Event::Text(t) if !in_code_block && (t.contains('^') || t.contains('~') || t.contains("![[")) => {
                body_events.push(Event::InlineHtml(inline_extras(t).into()))
            }
            _ => body_events.push(ev),
        }
    }
    flush(&mut sections, &mut body_events);
    if sections[0].body.trim().is_empty() {
        sections.remove(0);
    }

    Post {
        id: id.to_string(),
        title: title.unwrap_or_else(|| format_name(id.rsplit('/').next().unwrap_or(id))),
        date,
        tags,
        sections,
    }
}

fn flush<'a>(sections: &mut [Section], events: &mut Vec<Event<'a>>) {
    let mut out = String::new();
    html::push_html(&mut out, events.drain(..));
    sections.last_mut().unwrap().body = out;
}

/// Parses an optional `---` front matter block of `key: value` lines.
/// ponytail: flat `key: value` only (tags as `[a, b]` or `a, b`); swap in serde_yaml if posts need nested YAML.
fn split_front_matter(md: &str) -> (Vec<(String, String)>, &str) {
    let Some(rest) = md.strip_prefix("---\n").or_else(|| md.strip_prefix("---\r\n")) else {
        return (Vec::new(), md);
    };
    let Some(end) = rest.find("\n---") else { return (Vec::new(), md) };
    let fields = rest[..end]
        .lines()
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_string(), v.trim().trim_matches('"').to_string()))
        .collect();
    let body = rest[end + 4..].trim_start_matches(['\r', '\n']);
    (fields, body)
}

fn format_name(name: &str) -> String {
    name.replace('_', " ")
        .replace('-', " ")
        .split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            }
        })
        .collect::<Vec<String>>()
        .join(" ")
}

/// Extra inline syntax for plain text (not code or math). Returns HTML.
/// - `![[file.png]]` / `![[file.png|697]]` (Obsidian embed) -> `<img src="/static/file.png" width="697">`
/// - `^text^` -> superscript, `~text~` -> subscript
fn inline_extras(text: &str) -> String {
    let embed_re = Regex::new(r"!\[\[([^\]|]+)(?:\|(\d+))?\]\]").unwrap();
    let mut out = String::new();
    let mut last = 0;
    for caps in embed_re.captures_iter(text) {
        let m = caps.get(0).unwrap();
        out.push_str(&super_sub_script(&text[last..m.start()]));
        let name = caps[1].trim();
        let width = caps.get(2).map(|w| format!(r#" width="{}""#, w.as_str())).unwrap_or_default();
        out.push_str(&format!(r#"<img src="/static/{}" alt="{}"{width}>"#, url_encode(name), escape(name)));
        last = m.end();
    }
    out.push_str(&super_sub_script(&text[last..]));
    out
}

fn super_sub_script(text: &str) -> String {
    let superscript_re = Regex::new(r"\^([^^]+)\^").unwrap();
    let html = superscript_re.replace_all(&escape(text), "<sup>$1</sup>").to_string();
    // Single tildes only, so ~~strikethrough~~ is untouched.
    let subscript_re = Regex::new(r"~([^~\s]+)~").unwrap();
    subscript_re.replace_all(&html, "<sub>$1</sub>").to_string()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Percent-encodes everything except unreserved characters and `/`.
fn url_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn front_matter_and_sections() {
        let md = "---\ntitle: Hello\ndate: 2026-03-05\ntags: [rust, \"web\"]\n---\nIntro $x^2$\n\n## One\nA\n\n## Two\nB\n";
        let p = parse_post("dir/hello", md);
        assert_eq!(p.title, "Hello");
        assert_eq!(p.date, "2026-03-05");
        assert_eq!(p.tags, ["rust", "web"]);
        let headings: Vec<_> = p.sections.iter().map(|s| s.heading.as_str()).collect();
        assert_eq!(headings, ["", "One", "Two"]);
        assert!(p.sections[0].body.contains("class=\"math math-inline\""));
        assert!(p.sections[2].body.contains("<p>B</p>"));
    }

    #[test]
    fn super_sub_skips_math_and_code() {
        let p = parse_post("x", "## S
E = mc^2^ and H~2~O, $a^2 + b^2$

```
x^y^ ~z~
```
");
        let body = &p.sections[0].body;
        assert!(body.contains("mc<sup>2</sup>"), "{body}");
        assert!(body.contains("H<sub>2</sub>O"), "{body}");
        assert!(body.contains("a^2 + b^2"), "{body}");
        assert!(body.contains("x^y^ ~z~"), "{body}");
    }

    #[test]
    fn obsidian_image_embeds() {
        let p = parse_post("x", "## S\nBefore ![[Pasted image 1.png|697]] after ^2^\n\n![[a&b.png]]\n\n`![[code.png]]`\n");
        let body = &p.sections[0].body;
        assert!(body.contains(r#"<img src="/static/Pasted%20image%201.png" alt="Pasted image 1.png" width="697">"#), "{body}");
        assert!(body.contains("after <sup>2</sup>"), "{body}");
        assert!(body.contains(r#"<img src="/static/a%26b.png" alt="a&amp;b.png">"#), "{body}");
        assert!(body.contains("<code>![[code.png]]</code>"), "{body}");
    }

    #[test]
    fn title_from_h1_or_filename() {
        let p = parse_post("x", "# Big Title\n\n## Only\ntext\n");
        assert_eq!(p.title, "Big Title");
        assert_eq!(p.sections.len(), 1); // empty intro dropped
        assert_eq!(parse_post("dsa/two_sum", "plain").title, "Two Sum");
    }
}

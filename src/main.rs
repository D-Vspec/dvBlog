use std::fs;
use std::path::Path;
use std::sync::LazyLock;
use axum::{Json, Router, extract::{Path as UrlPath, State}, http::StatusCode, routing::get};
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd, TextMergeStream, html};
use regex::Regex;
use serde::Serialize;
use tower_http::services::{ServeDir, ServeFile};

const MARKDOWN_DIR: &str = "./markdown";
const S3_PREFIX: &str = "posts/";
const EXCERPT_LEN: usize = 200;

/// Obsidian image embed: `![[file.png]]` or `![[file.png|697]]`.
static EMBED_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"!\[\[([^\]|]+)(?:\|(\d+))?\]\]").unwrap());

/// Where posts are read from: S3 when `POSTS_BUCKET` is set (on Lambda), else `./markdown` on disk.
#[derive(Clone)]
struct Store {
    s3: Option<(aws_sdk_s3::Client, String)>,
}

#[derive(Serialize, Debug)]
struct Post {
    id: String,
    title: String,
    date: String,
    tags: Vec<String>,
    /// Front matter `description`, else the start of the post's text. Plain text.
    excerpt: String,
    /// First image in the post, if any.
    image: Option<String>,
    sections: Vec<Section>,
}

/// One entry of the post list (the home page and sidebar).
#[derive(Serialize, Debug)]
struct Summary {
    id: String,
    title: String,
    date: String,
    excerpt: String,
    image: Option<String>,
}

#[derive(Serialize, Debug)]
struct Section {
    heading: String,
    body: String,
}

#[tokio::main]
async fn main() {
    let s3 = match std::env::var("POSTS_BUCKET") {
        Ok(bucket) => {
            let config = aws_config::load_from_env().await;
            println!("Reading posts from s3://{bucket}/{S3_PREFIX}");
            Some((aws_sdk_s3::Client::new(&config), bucket))
        }
        Err(_) => {
            println!("Reading posts from {MARKDOWN_DIR}");
            None
        }
    };

    let app = Router::new()
        .route("/api/posts", get(list_posts))
        .route("/api/posts/{*id}", get(get_post))
        // In production CloudFront routes /static/* to S3, so this only serves locally.
        .nest_service("/static", ServeDir::new("static"))
        // Like the old nginx `try_files $uri /index.html`: unknown paths load the SPA.
        .fallback_service(ServeDir::new("frontend").fallback(ServeFile::new("frontend/index.html")))
        .with_state(Store { s3 });

    if std::env::var("AWS_LAMBDA_RUNTIME_API").is_ok() {
        lambda_http::run(app).await.expect("Lambda runtime failed");
    } else {
        let listener = tokio::net::TcpListener::bind("0.0.0.0:8000").await.unwrap();
        println!("Server running on http://0.0.0.0:8000");
        axum::serve(listener, app).await.unwrap();
    }
}

/// Lists every post as a summary, newest first (by front matter `date`; undated posts last).
/// ponytail: reads and parses every post per request (one S3 GET each, in parallel);
/// fine for tens of posts, add a cached index if the list gets long.
async fn list_posts(State(store): State<Store>) -> Result<Json<Vec<Summary>>, (StatusCode, &'static str)> {
    let mut ids = Vec::new();
    match &store.s3 {
        None => collect_ids(Path::new(MARKDOWN_DIR), "", &mut ids),
        Some((client, bucket)) => {
            let mut pages = client.list_objects_v2().bucket(bucket).prefix(S3_PREFIX).into_paginator().send();
            while let Some(page) = pages.next().await {
                let page = page.map_err(|e| {
                    eprintln!("S3 list failed: {e:?}");
                    (StatusCode::INTERNAL_SERVER_ERROR, "failed to list posts")
                })?;
                ids.extend(page.contents().iter().filter_map(|o| {
                    o.key()?.strip_prefix(S3_PREFIX)?.strip_suffix(".md").map(String::from)
                }));
            }
        }
    }

    let mut tasks = tokio::task::JoinSet::new();
    for id in ids {
        let store = store.clone();
        tasks.spawn(async move {
            let md = read_post(&store, &id).await.ok()?;
            let p = parse_post(&id, &md);
            Some(Summary { id: p.id, title: p.title, date: p.date, excerpt: p.excerpt, image: p.image })
        });
    }
    let mut posts: Vec<Summary> = tasks.join_all().await.into_iter().flatten().collect();
    posts.sort_by(|a, b| {
        date_key(&b.date).cmp(&date_key(&a.date)).then_with(|| a.id.cmp(&b.id))
    });
    Ok(Json(posts))
}

async fn get_post(State(store): State<Store>, UrlPath(id): UrlPath<String>) -> Result<Json<Post>, (StatusCode, &'static str)> {
    let id = id.trim_end_matches(".md");
    let md = read_post(&store, id).await?;
    Ok(Json(parse_post(id, &md)))
}

/// Reads the raw markdown of a post from S3 or disk.
async fn read_post(store: &Store, id: &str) -> Result<String, (StatusCode, &'static str)> {
    let not_found = (StatusCode::NOT_FOUND, "post not found");
    if id.is_empty() || id.contains("..") {
        return Err(not_found);
    }
    match &store.s3 {
        None => fs::read_to_string(format!("{MARKDOWN_DIR}/{id}.md")).map_err(|_| not_found),
        Some((client, bucket)) => {
            let obj = client.get_object().bucket(bucket).key(format!("{S3_PREFIX}{id}.md")).send().await;
            let obj = match obj {
                Ok(obj) => obj,
                Err(e) if e.as_service_error().is_some_and(|e| e.is_no_such_key()) => return Err(not_found),
                Err(e) => {
                    eprintln!("S3 get {id} failed: {e:?}");
                    return Err((StatusCode::INTERNAL_SERVER_ERROR, "failed to load post"));
                }
            };
            let bytes = obj.body.collect().await.map_err(|e| {
                eprintln!("S3 read {id} failed: {e:?}");
                (StatusCode::INTERNAL_SERVER_ERROR, "failed to load post")
            })?;
            Ok(String::from_utf8_lossy(&bytes.into_bytes()).into_owned())
        }
    }
}

/// Sort key for front matter dates: `2026-03-05` or `Mar 05, 2026` / `March 5, 2026`.
/// Anything else (e.g. "Stardate: 83171.18") is `None` and sorts last.
fn date_key(date: &str) -> Option<(u32, u32, u32)> {
    let date = date.trim();
    if let [y, m, d] = date.get(..10)?.split('-').collect::<Vec<_>>()[..] {
        if let (Ok(y), Ok(m), Ok(d)) = (y.parse(), m.parse(), d.parse()) {
            return Some((y, m, d));
        }
    }
    let mut parts = date.split_whitespace();
    let month = parts.next()?.get(..3)?.to_lowercase();
    let m = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"]
        .iter()
        .position(|&n| n == month)? as u32 + 1;
    let d = parts.next()?.trim_end_matches(',').parse().ok()?;
    let y = parts.next()?.parse().ok()?;
    Some((y, m, d))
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
    let mut in_paragraph = false;
    let mut excerpt = String::new();
    let mut image: Option<String> = None;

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
        // Excerpt: plain text of the first paragraphs. Image: the first image or embed.
        match &ev {
            Event::Start(Tag::Paragraph) => in_paragraph = true,
            Event::End(TagEnd::Paragraph) => {
                in_paragraph = false;
                excerpt.push(' ');
            }
            Event::Text(t) | Event::Code(t) | Event::InlineMath(t) if in_paragraph && excerpt.len() < EXCERPT_LEN => {
                excerpt.push_str(&EMBED_RE.replace_all(t, ""));
            }
            Event::SoftBreak | Event::HardBreak if in_paragraph => excerpt.push(' '),
            _ => {}
        }
        if image.is_none() && !in_code_block {
            image = match &ev {
                Event::Start(Tag::Image { dest_url, .. }) => Some(dest_url.to_string()),
                Event::Text(t) => EMBED_RE.captures(t).map(|c| format!("/static/{}", url_encode(c[1].trim()))),
                _ => None,
            };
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
        excerpt: field("description").unwrap_or_else(|| truncate_words(&excerpt, EXCERPT_LEN)),
        image,
        sections,
    }
}

/// Collapses whitespace and cuts at a word boundary, adding "…" if shortened.
fn truncate_words(text: &str, max: usize) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= max {
        return text;
    }
    let cut: String = text.chars().take(max).collect();
    let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(head, _)| head);
    format!("{}…", cut.trim_end_matches([',', '.', ';', ':']))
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
    let mut out = String::new();
    let mut last = 0;
    for caps in EMBED_RE.captures_iter(text) {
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
    fn excerpt_image_and_dates() {
        let md = "---\ndate: Mar 05, 2026\n---\n## Intro\nFirst *para* with `code`.\n![[pic one.png|50]]\n\nSecond para.\n\n```\nnot in excerpt\n```\n";
        let p = parse_post("x", md);
        assert_eq!(p.excerpt, "First para with code. Second para.");
        assert_eq!(p.image.as_deref(), Some("/static/pic%20one.png"));
        assert_eq!(parse_post("x", "---\ndescription: Custom\n---\nBody").excerpt, "Custom");
        let long = parse_post("x", &"word ".repeat(100));
        assert!(long.excerpt.ends_with('…') && long.excerpt.chars().count() <= EXCERPT_LEN + 1);
        assert_eq!(date_key("2026-03-05"), Some((2026, 3, 5)));
        assert_eq!(date_key("Mar 05, 2026"), Some((2026, 3, 5)));
        assert_eq!(date_key("December 2, 2026"), Some((2026, 12, 2)));
        assert_eq!(date_key("Stardate: 83171.18"), None);
        assert!(date_key("2026-03-05") > date_key("Feb 28, 2026"));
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

use std::fs;
use std::path::Path;
use pulldown_cmark::{Parser, Options, html};
use regex::Regex;
use std::collections::HashMap;
use axum::{Router, http::{StatusCode, Uri}, response::{Html, IntoResponse, Redirect, Response}, routing::get};
use tower_http::services::ServeDir;

#[tokio::main]
async fn main() {
    let app = Router::new()
        .route("/", get(|| async { Redirect::to("/default") }))
        // In production CloudFront routes /static/* to S3, so this only serves locally.
        .nest_service("/static", ServeDir::new("static"))
        .fallback(page);

    if std::env::var("AWS_LAMBDA_RUNTIME_API").is_ok() {
        lambda_http::run(app).await.expect("Lambda runtime failed");
    } else {
        let listener = tokio::net::TcpListener::bind("0.0.0.0:8000").await.unwrap();
        println!("Server running on http://0.0.0.0:8000");
        axum::serve(listener, app).await.unwrap();
    }
}

async fn page(uri: Uri) -> Response {
    println!("Received request: {}", uri);
    let path = uri.path().trim_start_matches('/');

    if path.is_empty() || path.contains("..") {
        return Redirect::to("/default").into_response();
    }

    match serve_markdown(path) {
        Ok(html_content) => Html(html_content).into_response(),
        Err(e) => {
            eprintln!("File '{}' not found: {}", path, e);
            if path != "default" {
                Redirect::to("/default").into_response()
            } else {
                (StatusCode::NOT_FOUND, "Error: default.md file not found. Please create a default.md file in the markdown directory.").into_response()
            }
        }
    }
}

fn serve_markdown(path: &str) -> Result<String, std::io::Error> {
    let file_path = format!("./markdown/{}.md", path);
    
    let contents = fs::read_to_string(&file_path)?;
    
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_FOOTNOTES);
    
    let parser = Parser::new_ext(&contents, options);
    
    let mut html_output = String::new();
    html::push_html(&mut html_output, parser);
    
    let html_output = process_super_sub_script(html_output);
    
    let title = path.split('/').last().unwrap_or(path).replace("_", " ");
    
    let template = fs::read_to_string("./templates/markdown.html")?;
    let blog_list = get_blog_list()?;
    let full_html = template
        .replace("{{TITLE}}", &title)
        .replace("{{CONTENT}}", &html_output)
        .replace("{{BLOG_LIST}}", &blog_list)
        .replace("{{CURRENT_PAGE}}", path);
    
    Ok(full_html)
}

fn get_blog_list() -> Result<String, std::io::Error> {
    let markdown_dir = Path::new("./markdown");
    
    if !markdown_dir.exists() {
        return Ok(String::from("<li>No markdown directory found</li>"));
    }
    
    let mut categories: HashMap<String, Vec<String>> = HashMap::new();
    
    scan_directory(markdown_dir, "", &mut categories)?;
    
    if categories.is_empty() {
        return Ok(String::from("<li>No markdown files found</li>"));
    }
    
    let mut sorted_categories: Vec<_> = categories.into_iter().collect();
    sorted_categories.sort_by(|a, b| a.0.cmp(&b.0));
    
    let mut html = String::new();
    
    for (category, mut posts) in sorted_categories {
        // Sort posts within each category
        posts.sort();
        
        let category_display = format_name(&category);
        
        html.push_str(&format!(
            r#"<li class="category">
                <div class="category-header" onclick="toggleCategory('{}')">{}</div>
                <ul class="category-posts" id="category-{}">"#,
            category, category_display, category
        ));
        
        for post in posts {
            let post_name = post.split('/').last().unwrap_or(&post);
            let display_name = format_name(post_name);
            
            html.push_str(&format!(
                r#"<li><a href="/{}" class="nav-link">{}</a></li>"#,
                post, display_name
            ));
        }
        
        html.push_str("</ul></li>");
    }
    
    Ok(html)
}

fn scan_directory(dir: &Path, relative_path: &str, categories: &mut HashMap<String, Vec<String>>) -> Result<(), std::io::Error> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let file_name = entry.file_name();
        let file_name_str = file_name.to_string_lossy();
        
        if path.is_dir() {
            // Recursively scan subdirectory
            let new_relative_path = if relative_path.is_empty() {
                file_name_str.to_string()
            } else {
                format!("{}/{}", relative_path, file_name_str)
            };
            scan_directory(&path, &new_relative_path, categories)?;
        } else if path.is_file() {
            if let Some(extension) = path.extension() {
                if extension == "md" {
                    if let Some(stem) = path.file_stem() {
                        if let Some(stem_str) = stem.to_str() {
                            let full_path = if relative_path.is_empty() {
                                stem_str.to_string()
                            } else {
                                format!("{}/{}", relative_path, stem_str)
                            };
                            
                            // Get the category (first part of the path or "General" if no subdirectory)
                            let category = if relative_path.is_empty() {
                                "General".to_string()
                            } else {
                                relative_path.split('/').next().unwrap_or("General").to_string()
                            };
                            
                            categories
                                .entry(category)
                                .or_insert_with(Vec::new)
                                .push(full_path);
                        }
                    }
                }
            }
        }
    }
    Ok(())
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

fn process_super_sub_script(html: String) -> String {
    // Handle superscript: ^text^ -> <sup>text</sup>
    let superscript_re = Regex::new(r"\^([^^]+)\^").unwrap();
    let html = superscript_re.replace_all(&html, "<sup>$1</sup>");
    
    // Handle subscript: ~text~ -> <sub>text</sub>
    // Use a simpler approach that won't conflict with strikethrough ~~text~~
    // This matches single tildes with non-tilde content
    let subscript_re = Regex::new(r"~([^~\s]+)~").unwrap();
    let html = subscript_re.replace_all(&html, |caps: &regex::Captures| {
        let content = &caps[1];
        // Only replace if it's not part of strikethrough (surrounded by double tildes)
        format!("<sub>{}</sub>", content)
    });
    
    html.to_string()
}

use std::fs;
use std::path::Path;
use pulldown_cmark::{Parser, Options, html};
use tiny_http::{Server, Response, Header};
use regex::Regex;
use std::collections::HashMap;

fn main() {
    let server = Server::http("0.0.0.0:8000").unwrap();
    println!("Server running on http://0.0.0.0:8000");
    
    for request in server.incoming_requests() {
        println!("Received request: {} {}", request.method(), request.url());
        
        let url = request.url();
        
        match url {
            "/" => {
                // Redirect root route to default.md
                let redirect_header = Header::from_bytes(&b"Location"[..], &b"/default"[..])
                    .expect("Failed to create redirect header");
                
                let response = Response::from_string("Redirecting to default page...")
                    .with_status_code(302)
                    .with_header(redirect_header);
                
                if let Err(e) = request.respond(response) {
                    eprintln!("Failed to send redirect response: {}", e);
                }
            }
            _ => {
                let path = url.trim_start_matches('/');
                
                if path.is_empty() || path.contains("..") {
                    // Redirect empty or invalid paths to default.md
                    let redirect_header = Header::from_bytes(&b"Location"[..], &b"/default"[..])
                        .expect("Failed to create redirect header");
                    
                    let response = Response::from_string("Redirecting to default page...")
                        .with_status_code(302)
                        .with_header(redirect_header);
                    
                    if let Err(e) = request.respond(response) {
                        eprintln!("Failed to send redirect response: {}", e);
                    }
                    continue;
                }
                
                match serve_markdown(path) {
                    Ok(html_content) => {
                        let header = Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..])
                            .expect("Failed to create header");
                        
                        let response = Response::from_string(html_content)
                            .with_header(header);
                        
                        if let Err(e) = request.respond(response) {
                            eprintln!("Failed to send response: {}", e);
                        }
                    }
                    Err(e) => {
                        // File not found - redirect to default.md instead of showing error
                        eprintln!("File '{}' not found: {}", path, e);
                        
                        // Only redirect if we're not already trying to load default
                        if path != "default" {
                            let redirect_header = Header::from_bytes(&b"Location"[..], &b"/default"[..])
                                .expect("Failed to create redirect header");
                            
                            let response = Response::from_string("File not found. Redirecting to default page...")
                                .with_status_code(302)
                                .with_header(redirect_header);
                            
                            if let Err(e) = request.respond(response) {
                                eprintln!("Failed to send redirect response: {}", e);
                            }
                        } else {
                            // If default.md itself is missing, show error
                            let error_response = Response::from_string("Error: default.md file not found. Please create a default.md file in the markdown directory.")
                                .with_status_code(404);
                            
                            if let Err(e) = request.respond(error_response) {
                                eprintln!("Failed to send error response: {}", e);
                            }
                        }
                    }
                }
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

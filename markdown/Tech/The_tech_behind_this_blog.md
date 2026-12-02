# Building a Rust-Powered Markdown Blog Server: A Deep Dive

Ever wondered how to build a lightweight, fast markdown blog server from scratch? This post breaks down a complete Rust implementation that serves markdown files as beautifully rendered HTML pages with automatic navigation generation and GitHub Flavored Markdown support.

## Architecture Overview

The system consists of three main components:
1. **HTTP Server** - Handles incoming requests and routing
2. **Markdown Processor** - Converts `.md` files to HTML with extensions
3. **Template Engine** - Injects content into HTML templates with navigation

## Core Dependencies

The project leverages several key Rust crates:

```rust
use std::fs;
use std::path::Path;
use pulldown_cmark::{Parser, Options, html};
use tiny_http::{Server, Response, Header};
use regex::Regex;
use std::collections::HashMap;
```

- `pulldown_cmark` - Fast CommonMark parser with GitHub extensions
- `tiny_http` - Lightweight HTTP server
- `regex` - Pattern matching for custom markdown extensions
- Standard library for file system operations

## HTTP Server Implementation

The server runs on localhost:8000 and handles routing with intelligent fallbacks:

```rust
fn main() {
    let server = Server::http("localhost:8000").unwrap();
    println!("Server running on http://localhost:8000");
    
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
            // ... handle other routes
        }
    }
}
```

### Smart Routing Logic

The system implements several clever routing features:

1. **Root Redirect** - The root path `/` automatically redirects to `/default`
2. **Security Check** - Paths containing `..` are rejected to prevent directory traversal
3. **Graceful Fallback** - Missing files redirect to the default page instead of showing errors
4. **Clean URLs** - `/article` serves `./markdown/article.md`

## Markdown Processing Pipeline

The `serve_markdown` function orchestrates the entire content processing pipeline:

```rust
fn serve_markdown(path: &str) -> Result<String, std::io::Error> {
    let file_path = format!("./markdown/{}.md", path);
    
    let contents = fs::read_to_string(&file_path)?;
    
    // Configure parser with GitHub Flavored Markdown extensions
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_FOOTNOTES);
    
    let parser = Parser::new_ext(&contents, options);
    
    // Convert to HTML
    let mut html_output = String::new();
    html::push_html(&mut html_output, parser);
    
    // Process superscript and subscript
    let html_output = process_super_sub_script(html_output);
    
    // Extract title from path (last part after the last /)
    let title = path.split('/').last().unwrap_or(path);
    
    let template = fs::read_to_string("./templates/markdown.html")?;
    let blog_list = get_blog_list()?;
    let full_html = template
        .replace("{{TITLE}}", title)
        .replace("{{CONTENT}}", &html_output)
        .replace("{{BLOG_LIST}}", &blog_list)
        .replace("{{CURRENT_PAGE}}", path);
    
    Ok(full_html)
}
```

### GitHub Flavored Markdown Support

The system enables several markdown extensions:
- **Tables** - Full table support with borders and styling
- **Strikethrough** - `~~deleted text~~` support
- **Task Lists** - Interactive checkboxes
- **Footnotes** - Academic-style references

### Custom Markdown Extensions

Beyond standard GFM, the system adds custom superscript and subscript support:

```rust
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
```

This allows writers to use:
- `^superscript^` for exponents like E=mc^2^
- `~subscript~` for chemical formulas like H~2~O

## Dynamic Navigation Generation

One of the most sophisticated features is automatic navigation generation by scanning the markdown directory:

```rust
fn get_blog_list() -> Result<String, std::io::Error> {
    let markdown_dir = Path::new("./markdown");
    
    if !markdown_dir.exists() {
        return Ok(String::from("<li>No markdown directory found</li>"));
    }
    
    let mut categories: HashMap<String, Vec<String>> = HashMap::new();
    
    // Recursively scan directories
    scan_directory(markdown_dir, "", &mut categories)?;
    
    if categories.is_empty() {
        return Ok(String::from("<li>No markdown files found</li>"));
    }
    
    // Sort categories alphabetically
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
```

### Recursive Directory Scanning

The system recursively scans subdirectories to organize content:

```rust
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
```

This creates a hierarchical navigation where:
- Files in `/markdown/` go to "General" category  
- Files in `/markdown/tutorials/` go to "Tutorials" category
- Files in `/markdown/projects/rust/` go to "Projects" category

### Human-Friendly Names

The system converts technical filenames to readable titles:

```rust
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
```

So `rust_web_servers` becomes "Rust Web Servers" in the navigation.

## Frontend Features

The HTML template includes sophisticated JavaScript functionality:

### Collapsible Categories

Categories can be expanded/collapsed with state persistence:

```javascript
function toggleCategory(categoryId) {
    const categoryPosts = document.getElementById('category-' + categoryId);
    const categoryHeader = document.querySelector(`[onclick="toggleCategory('${categoryId}')"]`);
    
    if (categoryPosts && categoryHeader) {
        categoryPosts.classList.toggle('collapsed');
        categoryHeader.classList.toggle('collapsed');
        
        // Save state to localStorage
        const isCollapsed = categoryPosts.classList.contains('collapsed');
        localStorage.setItem('category-' + categoryId, isCollapsed ? 'collapsed' : 'expanded');
    }
}
```

### Mobile Responsive Design

The sidebar automatically collapses on mobile with a hamburger menu:

```css
@media (max-width: 768px) {
    .sidebar {
        transform: translateX(-100%);
        transition: transform 0.3s ease;
    }
    
    .sidebar.show {
        transform: translateX(0);
    }
    
    .main-content {
        margin-left: 0;
        max-width: 100%;
    }
    
    .sidebar-toggle {
        display: block;
    }
}
```

### Syntax Highlighting

Code blocks get automatic syntax highlighting via highlight.js with a custom dark theme:

```css
.hljs-keyword,
.hljs-selector-tag,
.hljs-subst {
    color: #ff6b6b !important;
    font-weight: bold !important;
}

.hljs-string,
.hljs-title,
.hljs-section {
    color: #51cf66 !important;
}
```

## Performance Considerations

The system is designed for speed:

1. **Single Binary** - No external dependencies at runtime
2. **Memory Efficiency** - Files are read on-demand, not cached
3. **Fast Parsing** - `pulldown_cmark` is one of the fastest markdown parsers
4. **Minimal Template Engine** - Simple string replacement instead of complex templating

## Directory Structure

The expected project structure is:

```
project/
├── src/
│   └── main.rs
├── markdown/
│   ├── default.md
│   ├── about.md
│   ├── tutorials/
│   │   ├── rust_basics.md
│   │   └── web_development.md
│   └── projects/
│       └── blog_system.md
└── templates/
    └── markdown.html
```

## Running the Server

Compile and run with:

```bash
cargo build --release
./target/release/your-blog-name
```

The server will start on `http://localhost:8000` and automatically:
- Serve your markdown files as HTML
- Generate navigation from your directory structure  
- Handle mobile devices with responsive design
- Provide syntax highlighting for code blocks

## Conclusion

This Rust-based markdown blog system demonstrates how a few hundred lines of code can create a powerful, fast, and maintainable blogging platform. The combination of Rust's performance, comprehensive markdown support, and thoughtful UX features creates an excellent foundation for technical writing.

The system's simplicity is its strength - no databases, no complex build processes, just markdown files and a single binary that serves them beautifully.


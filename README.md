# blog

A small, fast markdown blog server written in Rust. Drop `.md` files into `markdown/` and they're served as styled HTML pages. The sidebar navigation is built automatically from the folder structure.

## Features

- **Zero-config content**: every `markdown/**/*.md` file becomes a page at `/<path-without-.md>`.
- **Automatic sidebar**: posts are grouped into collapsible categories by their top-level folder. Top-level files go under **General**.
- **GitHub-flavoured markdown**: tables, strikethrough, task lists and footnotes (via `pulldown-cmark`).
- **Extra inline syntax**: `^text^` becomes <sup>superscript</sup> and `~text~` becomes <sub>subscript</sub>.
- **Syntax highlighting** for code blocks, via highlight.js (loaded from a CDN).
- **Table of contents** generated from page headings, with the current heading highlighted as you scroll.
- **Responsive dark theme** with a mobile sidebar.
- **Safe fallbacks**: `/`, unknown pages and paths containing `..` all redirect to `/default`.
- **Tiny footprint**: one ~250-line binary with three dependencies (`tiny_http`, `pulldown-cmark`, `regex`).

## Quick start

### Run locally

Requires a recent stable Rust toolchain.

```bash
cargo run --release
```

Then open <http://localhost:8000>.

The server reads `./markdown` and `./templates` relative to the **current working directory**, so run it from the repo root.

### Run with Docker

```bash
docker build -t blog .
docker run -p 8000:8000 blog
```

The image uses a multi-stage build: it compiles on `rust:1.78`, then runs on `debian:bookworm-slim` with the content and templates copied into `/app`.

## Writing posts

```
markdown/
├── default.md                      → /default (home page, required)
├── dsa/
│   └── parenthesis.md              → /dsa/parenthesis       (category "Dsa")
└── Tech/
    └── The_tech_behind_this_blog.md → /Tech/The_tech_behind_this_blog (category "Tech")
```

- **URL** = file path relative to `markdown/`, without `.md`.
- **Page title** = file name with `_` replaced by spaces.
- **Sidebar labels**: `_` and `-` become spaces, and each word is capitalised.
- **Nesting**: only the first folder level sets the category. Deeper folders are listed under their top-level category.
- `default.md` must exist. If it's missing, `/default` returns a 404 explaining that.

Content is read from disk on every request, so new or edited posts show up without a restart. A code change still needs a rebuild.

## Project structure

```
.
├── src/main.rs              # HTTP server, routing, markdown rendering, sidebar generation
├── templates/
│   ├── markdown.html        # Page template (styles and scripts are inlined)
│   ├── styles/*.css         # Modular CSS (reference copy, not currently served)
│   └── js/*.js              # Modular JS (reference copy, not currently served)
├── markdown/                # Blog content
├── Cargo.toml
└── Dockerfile
```

### Template placeholders

`templates/markdown.html` is plain HTML. The server does simple string replacement on these placeholders:

| Placeholder        | Replaced with                                  |
|--------------------|------------------------------------------------|
| `{{TITLE}}`        | Page title derived from the file name          |
| `{{CONTENT}}`      | Rendered HTML of the markdown file             |
| `{{BLOG_LIST}}`    | `<li>` entries for the sidebar navigation      |
| `{{CURRENT_PAGE}}` | Request path, used to highlight the active link |

## How it works

1. `tiny_http` listens on `0.0.0.0:8000`.
2. `/` redirects (302) to `/default`. Other paths are trimmed and checked for `..`.
3. `markdown/<path>.md` is read and rendered by `pulldown-cmark`, with GFM extensions enabled.
4. A regex pass adds the superscript and subscript syntax.
5. `markdown/` is scanned recursively to build the categorised sidebar.
6. The placeholders in the template are filled in, and the page is returned as `text/html`.

If the file is missing, the server redirects to `/default`.

For a full walkthrough, see the post [`markdown/Tech/The_tech_behind_this_blog.md`](markdown/Tech/The_tech_behind_this_blog.md).

## Configuration

There's no config file yet. The values below are hard-coded:

| Setting       | Value          | Where                     |
|---------------|----------------|---------------------------|
| Bind address  | `0.0.0.0:8000` | `src/main.rs`             |
| Content dir   | `./markdown`   | `src/main.rs`             |
| Template      | `./templates/markdown.html` | `src/main.rs` |
| Front-end tuning (scroll offset, breakpoints, feature flags) | `BlogConfig` | inline script in the template |

## Known limitations

- Static files aren't served: there's no route for images, CSS or JS. Use a CDN or an external URL for assets.
- The server handles one request at a time. That's fine for a personal blog, but not built for heavy traffic.
- The template and sidebar are rebuilt on every request, with no caching.
- The subscript regex runs on the rendered HTML, so a `~word~` inside a code block is converted too.

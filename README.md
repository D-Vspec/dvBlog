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
- **Runs anywhere**: the same binary is a normal local server (`cargo run`) and an AWS Lambda function (`axum` + `lambda_http`).

## Quick start

### Run locally

Requires a recent stable Rust toolchain.

```bash
cargo run --release
```

Then open <http://localhost:8000>.

The server reads `./markdown` and `./templates` relative to the **current working directory**, so run it from the repo root.

Files in `static/` are served at `/static/...` (for demo JS, WASM and images).

## Deploy (AWS Lambda + CloudFront)

```
Cloudflare DNS (CNAME, not proxied) -> CloudFront (custom domain + ACM certificate)
   |- /static/*  -> S3 bucket (private, via Origin Access Control)
   '- everything else -> Lambda function URL (Rust, arm64)
```

The infrastructure is in `template.yaml` (AWS SAM). It costs about $0 a month on the always-free tiers.

### One-time setup

1. Install [cargo-lambda](https://www.cargo-lambda.info/) (`cargo install cargo-lambda`, which also needs `zig`) and the [AWS SAM CLI](https://docs.aws.amazon.com/serverless-application-model/latest/developerguide/install-sam-cli.html).
2. In the ACM console in **us-east-1**, request a certificate for your domain with DNS validation (CloudFront only accepts us-east-1 certificates, even though the stack runs in ap-south-1). Add the validation CNAME in Cloudflare (proxy off) and wait for the status "Issued".
3. Build once, then run the guided deploy to save your settings in `samconfig.toml`:
   ```bash
   cargo lambda build --release --arm64 --output-format zip --include markdown --include templates
   sam deploy --guided --stack-name blog --profile personal --region ap-south-1 --capabilities CAPABILITY_IAM
   ```
   Enter `DomainName` and `CertificateArn` when prompted.
4. In Cloudflare, point the domain at the `CloudFrontDomain` stack output with a CNAME, **proxy off** (grey cloud).

### Every deploy

```bash
./deploy.sh
```

This builds the Lambda package (binary + `markdown/` + `templates/`), deploys the stack and syncs `static/` to S3. New posts need a deploy because the markdown is packaged with the function.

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

When running locally, content is read from disk on every request, so new or edited posts show up without a restart. On Lambda, posts are packaged with the function, so publishing needs `./deploy.sh`.

## Project structure

```
.
├── src/main.rs              # HTTP server, routing, markdown rendering, sidebar generation
├── static/                  # Demo assets, served from S3 at /static/*
├── templates/
│   ├── markdown.html        # Page template (styles and scripts are inlined)
│   ├── styles/*.css         # Modular CSS (reference copy, not currently served)
│   └── js/*.js              # Modular JS (reference copy, not currently served)
├── markdown/                # Blog content
├── template.yaml            # AWS SAM: Lambda, S3, CloudFront
├── deploy.sh                # Build + deploy + sync static assets
└── Cargo.toml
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

1. `axum` handles requests: locally on `0.0.0.0:8000`, or via `lambda_http` when running on Lambda (detected by the `AWS_LAMBDA_RUNTIME_API` env var).
2. `/` redirects to `/default`. `/static/*` serves files from `static/` (on AWS, CloudFront sends these to S3 instead). Other paths are trimmed and checked for `..`.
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
| Bind address (local) | `0.0.0.0:8000` | `src/main.rs`      |
| Deploy profile, region, stack | `personal`, `ap-south-1`, `blog` | `deploy.sh` |
| Content dir   | `./markdown`   | `src/main.rs`             |
| Template      | `./templates/markdown.html` | `src/main.rs` |
| Front-end tuning (scroll offset, breakpoints, feature flags) | `BlogConfig` | inline script in the template |

## Known limitations

- Pages are rendered on every request, with no caching (CloudFront caching is disabled for pages so changes show up immediately).
- The Lambda function URL is public, so it can be called directly, bypassing CloudFront.
- The subscript regex runs on the rendered HTML, so a `~word~` inside a code block is converted too.

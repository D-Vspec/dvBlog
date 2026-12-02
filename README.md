# blog

A small, fast markdown blog written in Rust. Drop `.md` files into `markdown/`. A Rust API turns them into JSON, and a single-page frontend (`frontend/`) renders them in the browser.

## Features

- **Zero-config content**: every `markdown/**/*.md` file is a post, opened at `/<path-without-.md>`.
- **Sidebar with search**: lists every post, filtered as you type.
- **Front matter**: optional `title`, `date` and `tags` at the top of a post; tags show in the top bar.
- **Section navigation**: each `##` heading becomes a section in the right-hand nav, highlighted as you scroll.
- **GitHub-flavoured markdown**: tables, strikethrough, task lists, footnotes and alerts (`> [!NOTE]`), via `pulldown-cmark`.
- **Math**: `$inline$` and `$$display$$`, rendered with KaTeX.
- **Extra inline syntax**: `^text^` becomes <sup>superscript</sup> and `~text~` becomes <sub>subscript</sub> (not inside code or math).
- **Images**: put the file in `static/` and embed it Obsidian-style with `![[file.png]]` or `![[file.png|697]]` (width in px), or with normal markdown `![alt](/static/file.png)`.
- **Syntax highlighting** for code blocks, via highlight.js.
- **Home page**: `/` shows the About Me post, then a **Past Blogs** list of posts newest first, each with its date, title, excerpt and first image. Set `description` in the front matter to choose the excerpt; otherwise the start of the post is used.
- **About me page**: loaded from `markdown/aboutMe.md`; also opened on its own from the ℹ button or the sidebar.
- **Runs anywhere**: the same binary is a normal local server (`cargo run`) and an AWS Lambda function (`axum` + `lambda_http`).

## Quick start

### Run locally

Requires Rust 1.94 or newer (the AWS SDK needs it). On Fedora, use rustup's toolchain (`~/.cargo/bin`) rather than the system `/usr/bin/cargo`.

```bash
cargo run --release
```

Then open <http://localhost:8000>.

Locally the server reads posts from `./markdown` and the frontend from `./frontend`, relative to the **current working directory**, so run it from the repo root. Set `POSTS_BUCKET=<bucket>` to read posts from S3 instead, as Lambda does.

Files in `static/` are served at `/static/...` (for demo JS, WASM and images).

## Deploy (AWS Lambda + CloudFront)

```
Cloudflare DNS (CNAME, not proxied) -> CloudFront (custom domain + ACM certificate)
   |- /static/*  -> S3 bucket static/ (private, via Origin Access Control)
   '- everything else -> Lambda function URL (Rust, arm64)
                            '- reads posts from S3 bucket posts/ (private, Lambda only)
```

The infrastructure is in `template.yaml` (AWS SAM). It costs about $0 a month on the always-free tiers.

### One-time setup

1. Install [cargo-lambda](https://www.cargo-lambda.info/) (`cargo install cargo-lambda`, which also needs `zig`) and the [AWS SAM CLI](https://docs.aws.amazon.com/serverless-application-model/latest/developerguide/install-sam-cli.html).
2. In the ACM console in **us-east-1**, request a certificate for your domain with DNS validation (CloudFront only accepts us-east-1 certificates, even though the stack runs in ap-south-1). Add the validation CNAME in Cloudflare (proxy off) and wait for the status "Issued".
3. Set `DOMAIN` and `CERT_ARN` at the top of `deploy.sh` (already set for dvblogs.com), then run `./deploy.sh`.
4. In Cloudflare, point the domain at the `CloudFrontDomain` stack output with a CNAME, **proxy off** (grey cloud).

### Publishing posts and images (no rebuild)

```bash
./publish.sh
```

Uploads `markdown/**/*.md` to `s3://<bucket>/posts/` and `static/` to `s3://<bucket>/static/`, mirroring deletions. Posts are read from S3 on every request, so changes are live as soon as the upload finishes. You can also upload a `.md` file to `posts/` from anywhere (console, CLI, CI) and it appears immediately.

### Deploying code changes

```bash
./deploy.sh
```

Builds the Lambda package (binary + `frontend/`), deploys the stack, then runs `publish.sh`. Needed only when `src/`, `frontend/` or `template.yaml` change.

### Automatic deploys (GitHub Actions)

Pushing to `main` deploys on its own:

| Changed files | Workflow | What it runs | Time |
|---|---|---|---|
| `markdown/**`, `static/**` | `.github/workflows/publish.yml` | `./publish.sh` (S3 upload) | ~20 s |
| `src/**`, `frontend/**`, `Cargo.*`, `template.yaml`, scripts | `.github/workflows/deploy.yml` | `cargo test`, then `./deploy.sh` | ~3–5 min |

Both can also be started by hand from the Actions tab. They sign in to AWS with GitHub's OIDC (no AWS keys stored in GitHub), using the `dvblog-github-deploy` role, which only `main` of this repo can assume and which can only touch this blog's resources. Create that role once:

```bash
aws cloudformation deploy --template-file ci/github-deploy-role.yaml --stack-name dvblog-github-deploy \
  --capabilities CAPABILITY_NAMED_IAM --region ap-south-1 --profile personal
```

## Writing posts

```
markdown/
├── aboutMe.md          → top of the home page, and the ℹ button (not in Past Blogs)
├── Tokenization.md     → /Tokenization
└── <folder>/<post>.md  → /<folder>/<post>  (folders are optional)
```

A post can start with optional front matter:

```markdown
---
title: Balanced parentheses
date: 2026-03-05            # or Mar 05, 2026; used to order the home page
description: One-line summary for the home page (optional)
tags: [dsa, stacks]
---
Intro text (shown before the first section).

## First section
...
```

- **Post id and URL** = file path relative to `markdown/`, without `.md`. The sidebar shows the file name made readable (`aboutMe` → "About Me", `two_sum` → "Two Sum").
- **Title**: front matter `title`, else the first `#` heading, else the file name (`_` and `-` become spaces, words capitalised).
- **Sections**: the post is split at each `##` heading. Text before the first `##` is shown without a heading.
- Front matter is flat `key: value` lines only (no nested YAML).

Posts are read on every request (from disk locally, from S3 on Lambda), so new or edited posts show up without a restart or redeploy.

## Project structure

```
.
├── src/main.rs              # HTTP server, posts API, markdown parsing (+ tests)
├── frontend/                # Single-page app: index.html, app.js, style.css, config.js
├── static/                  # Demo assets, served from S3 at /static/*
├── markdown/                # Blog content
├── template.yaml            # AWS SAM: Lambda, S3, CloudFront
├── deploy.sh                # Build + deploy code, then publish.sh
├── publish.sh               # Upload posts and static assets to S3
├── ci/github-deploy-role.yaml  # IAM role GitHub Actions uses to deploy (OIDC)
├── .github/workflows/       # deploy.yml (code), publish.yml (posts/assets)
└── Cargo.toml
```

## How it works

1. `axum` handles requests: locally on `0.0.0.0:8000`, or via `lambda_http` when running on Lambda (detected by the `AWS_LAMBDA_RUNTIME_API` env var).
2. `GET /api/posts` returns `[{ id, title, date, excerpt, image }]`, newest first, from `s3://<bucket>/posts/` when `POSTS_BUCKET` is set (on Lambda) or `./markdown` otherwise.
3. `GET /api/posts/<id>` reads `<id>.md` from the same place, parses the front matter, renders the markdown with `pulldown-cmark` and splits it into sections at `##` headings. It returns `{ id, title, date, tags, sections: [{ heading, body }] }`, or 404 if the post doesn't exist or the id contains `..`.
4. `/static/*` serves files from `static/` (on AWS, CloudFront sends these to S3 instead).
5. Everything else is served from `frontend/`, falling back to `index.html` for unknown paths. `app.js` reads the post id from the URL and fetches it from the API (`BACKEND_URL` in `frontend/config.js`).

Run the tests with `cargo test`.

## Configuration

There's no config file yet. The values below are hard-coded:

| Setting       | Value          | Where                     |
|---------------|----------------|---------------------------|
| Bind address (local) | `0.0.0.0:8000` | `src/main.rs`      |
| Deploy profile, region, stack | `personal`, `ap-south-1`, `blog` | `deploy.sh` |
| Posts (local) | `./markdown`   | `src/main.rs`             |
| Posts (Lambda) | `s3://<bucket>/posts/` via `POSTS_BUCKET` | `template.yaml` |
| Frontend dir  | `./frontend`   | `src/main.rs`             |
| API base URL used by the frontend | `/api` | `frontend/config.js` |

## Known limitations

- Posts are fetched from S3 and parsed on every request, with no caching (CloudFront caching is disabled for the API and frontend). The S3 read adds roughly 10–60 ms per request.
- Running locally with `POSTS_BUCKET` and an AWS CLI login-session profile needs exported credentials: `eval "$(aws configure export-credentials --profile personal --format env)"`.
- Clicking a post in the sidebar doesn't change the URL, so the address bar only reflects the post you opened directly.
- The Lambda function URL is public, so it can be called directly, bypassing CloudFront.

# Yukon Docs

This is the end-user guide for [Yukon](../../README.md). It covers source builds, browsing, configuration and the CLI. [Doccupine](https://doccupine.com) generates a local Next.js site from the MDX files in `docs/`.

Start with [Welcome to Yukon](docs/index.mdx) or [Build and update](docs/install.mdx). Keep planned interface changes in [Appearance](docs/appearance.mdx) aligned with the [design guide](../../spec/design-system/README.md). Describe the controls in the current build separately.

Only the sources are committed. The generated site (`nextjs-app/`) is rebuilt from them every time and is ignored by Git.

## What's in here

| Path              | What it is                                                        |
| ----------------- | ----------------------------------------------------------------- |
| `docs/`           | The pages, one `.mdx` file each. `docs/cli/` is the Command Line section. |
| `config.json`     | Site name, description, favicon, share image and local URL.      |
| `theme.json`      | Colors and logo for the help site.                            |
| `fonts.json`      | The Allo font, served from `public/fonts/`.                       |
| `links.json`      | Header links.                                                     |
| `doccupine.json`  | Source folder, output folder, port and package manager.      |
| `icon.png`        | The Yukon favicon.                                  |
| `apple-icon.png`  | The icon iPhones show when the site is added to the home screen.  |
| `public/`         | Logos, font, fallback `favicon.ico` and share image, copied into the site. |

## Run it locally

Use Node.js 24 from the repository root.

```bash
cd apps/docs
npm ci
npm run dev
```

Open [the local site](http://localhost:3000). The site reloads when you save a page.

This folder has its own `package-lock.json` and uses npm independently of the pnpm workspace.

## Write a page

Add an `.mdx` file to `docs/` with the following frontmatter.

```yaml
---
title: "Page title"
description: "One line for search results and link previews."
date: "2026-12-01"
category: "Browsing"
categoryOrder: 1
categoryIcon: "panel-left"
order: 2
---
```

`category` and `categoryOrder` place the page in the sidebar, and `order` sorts it within its category. Icons are [Lucide](https://lucide.dev/icons) names. Built-in components such as `Callout`, `Steps`, `Tabs`, `Cards` and `Accordion` work without imports. See the [Doccupine docs](https://docs.doccupine.com) for each one.

## Verify changes

From `apps/docs`, run the subpath tests and preview the pages you changed. Check navigation, code samples, and links to other sections.

```bash
node --test scripts/prepare-subpath.test.mjs
```

With the repository's pinned TypeScript dependency available, run `node --test apps/docs/scripts/*.test.mjs` from the repository root. This also checks the CLI examples and the Command Line version against [the plugin manifest](../browser/official-plugins.json).

## Hosting and packaging

Yukon has no public help domain or active deployment workflow. The URL in `config.json` is for local previews. The [deployment templates](../../.github/workflow-templates/) and [container files](../../infra/docs/) describe an optional server build. Pushing changes to `main` does not publish this site.

To check the package locally with Docker, run these commands from the repository root.

```bash
npm ci --prefix infra/hexclave-cli --ignore-scripts --no-audit --no-fund
infra/docs/deploy.sh build
node infra/hexclave-cli/check-uploads.mjs
```

The container build generates `nextjs-app/` and runs `scripts/prepare-subpath.mjs /docs` for a standalone server mounted under `/docs`. The local build produces `infra/docs/app.tar`. Before configuring a public server, set the final site URL in `config.json` and check the generated sitemap, metadata, Markdown links and MCP endpoints against the chosen mount path.

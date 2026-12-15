# terredactal developer docs

The Blume site for terredactal's developer documentation. It builds from this
directory and is deployed as its own Cloudflare Pages project.

## Layout

- `blume.config.ts` - the site. Content lives in `docs/`, because Blume's content
  directory is `docs` relative to the project root and this directory is the
  Pages root.
- `docs/` - the pages, as `.mdx` with a `meta.ts` per group for order and titles.
- `brand/tokens.css` - a copy of `brand/tokens.css` from
  `webfold-ai/webfold-website`, the Webfold design tokens. The source of truth is
  that repository; this copy is read at build time for the accent colour.
- `checks/` - the checks the build runs over the export: the llms.txt index, the
  Markdown tables, and the rendered contract. They are adapted from the website's
  `docs-site/checks/`, with `site.mjs` holding this site's origin and facts.
- `wrangler.toml` - `pages_build_output_dir = "./dist"`.

The API reference and explorer pages are generated from `../openapi.yaml` by
`blume/reference`, so the spec stays the single source and is not copied here.

## Build

Requires Node 22 or newer (Blume's CLI uses `import.meta.dirname`).

```sh
bun install --frozen-lockfile
bun run build          # blume build && node checks/run.mjs
bun run test           # node --test checks/
```

`blume build` writes to `dist/`. The build script then runs the checks; a
failure fails the build.

## Deployment

Cloudflare Pages, root directory `docs`, production branch `main`:

| Setting | Value |
|---|---|
| Build command | `bun install --frozen-lockfile && bun run build` |
| Build output directory | `dist` |
| Root directory | `docs` |

The site's intended custom hostname is `terredactal.docs.webfold.ai` (the origin the checks
read, `site.mjs`); it did not resolve on 2026-12-15, so the `*.pages.dev` URL of the Pages
project is the live one. Every page's header links back to [webfold.ai](https://webfold.ai).

## Rendering check

`checks/render.mjs` opens the built export in Chromium at desktop and mobile
viewports and asserts the index and one deep page have a visible heading,
non-empty body text and computed styles, and it writes screenshots. It needs
Playwright and a browser, so it is not part of the Pages build:

```sh
bun add -d playwright
python3 -m http.server 4173 --directory dist &
node checks/render.mjs
```

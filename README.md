# Playbook Map Collection

An interactive reference for organization design, brand building, and agentic organizations. The collection includes a cross-playbook map, ontology, ratings, and search.

## Local development

Use Node.js 24 or later.

```sh
npm ci
npm run check
npm start
```

Open [the local collection](http://127.0.0.1:4173/). The language picker supports English, 简体中文, and 繁體中文. Share a localized deep link with `?lang=zh-CN#map` or `?lang=zh-TW#onto`. The locale dictionary covers the main interface and map canvas. The original research prose, source titles, other diagrams, and searchable corpus retain their original language.

- `public/index.html` contains the editable collection markup and its legacy interactions.
- `src/i18n.ts` contains the TypeScript locale dictionary and picker behavior. Run `npm run build` after editing it.
- `scripts/` contains the TypeScript local server, archive, and checks. The app needs no runtime npm dependencies. The Rust service runs independently of the TypeScript frontend.

## Source links

The [source index](sources/README.md) lists external references. The machine-readable index is in `sources/index.json`.

## Rust API and MCP

Build the shared read-only service with `cargo build --locked --release`.
It embeds the collection and source index at build time. Rebuild when either
changes.

Start the HTTP API with `./target/release/aorg api`. It binds to
`127.0.0.1:4174`. Set `AORG_API_PORT` to change the port.

| Endpoint | Result |
| --- | --- |
| `GET /health` | Service status |
| `GET /api/playbooks` | Collection views and IDs |
| `GET /api/playbooks/org?offset=0` | Up to 8,000 characters of view text |
| `GET /api/sources?q=arxiv&offset=0` | Up to 25 source titles and URLs |

Use the response's `next_offset` to request the next page.

For MCP, configure your client to launch the release binary over stdio.
Replace the example path with the absolute path to your compiled binary.

```json
{
  "mcpServers": {
    "aorg": {
      "command": "/absolute/path/to/aorg",
      "args": ["mcp"]
    }
  }
}
```

The tools are `list_playbooks`, `read_playbook`, and `search_sources`.
The client launches MCP on demand. The HTTP API does not need to be running
for MCP to work.

Validate Rust changes with `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked`.

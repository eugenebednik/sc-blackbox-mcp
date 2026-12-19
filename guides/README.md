# Guides

Every file `guides/<group>/<id>.md` is embedded in the program at build time and served by
the tool `sdk_guide`. Adding a guide is adding a file: nothing else has to change.

- `<group>` is `general` for guides that apply to every API, or the id of an API module
  (today: `telemetry`).
- `<id>` is the name an agent asks for: `sdk_guide` with `topic` set to the id.
- A guide starts with a small header between two `---` lines:

  ```
  ---
  title: Getting started
  summary: One sentence that says when to read this guide.
  order: 10
  ---
  ```

  `title` and `summary` appear in the list that `sdk_guide` returns with no topic. `order`
  sorts that list (lower first; guides without it come last, by id). Without a header, the
  first `# ` heading is the title and the summary is empty.
- Write for an agent on any model in any MCP client: plain words, tool names of this server
  only, no client's own tool names.

This file is not a guide: only files in sub-folders are embedded.

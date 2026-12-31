# rtipp agent guide

Read this file for every request. Use standard technical English. Keep replies terse unless asked for more detail.

Before changing `scripts/`, `mise.toml`, dependencies or toolchain versions, read the [tooling rules](docs/reference/tooling.md). For other tasks, use the [documentation index](docs/README.md). Read only what the task requires.

Make the smallest complete change. Do not add dependencies without approval. Run `mise run check` after code changes and `mise run docs:check` after documentation changes. Report any checks you skipped.

Keep rtipp read-only and native to Apple silicon. Never block the UI on collection or log live process data. Use invented data in tests and shared examples. Treat `neohtop/` as read-only.

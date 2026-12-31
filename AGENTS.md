# rtipp agent guide

Read this file for every request. Use standard technical English. Keep replies terse unless asked for more detail.

Work only on the task you were given. Do not take work from archived assignments in `docs/PLAN.md`.

Before changing `scripts/`, `mise.toml`, dependencies or toolchain versions, read the [tooling rules](docs/reference/tooling.md). For other tasks, use the [documentation index](docs/README.md). Read only what the task requires.

Make the smallest complete change. Update the affected documentation, not every file. Do not add dependencies without approval. Run `mise run check` after code changes and `mise run docs:check` after documentation changes. Test nontrivial logic, verify UI changes with the [native walkthrough](docs/PLAN.md#native-walkthrough) on hardware and never infer native speed or power use from headless results. Report skipped checks.

Keep rtipp read-only and native to Apple silicon. Never block the UI on collection or log live process data. Use invented data in tests and shared examples. Treat `neohtop/` as read-only.

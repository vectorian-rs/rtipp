# rtipp agent guide

Read this file for every request. Use standard technical English. Keep replies terse unless asked for more detail.

Read only the [documentation](docs/README.md) relevant to the task. The index links to current pages as they move.

- `reference/` — behavior, commands, metrics and [documentation standards](docs/reference/documentation.md)
- `explanation/` — architecture and mechanisms
- `evidence/` — measurements and experiments
- `decisions/` — design choices and trade-offs
- `roadmap/` — priorities and planned work, not assignments
- `assets/` — diagrams and examples
- `archive/` — historical material, not current instructions

Make the smallest complete change. Run relevant checks and report gaps. Keep rtipp read-only and native to Apple silicon. Never block the UI on collection or log live process data. Use invented data in tests and shared examples. Treat `neohtop/` as read-only.

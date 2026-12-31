import { expect, test } from "bun:test";
import { check, page, type Pages } from "./markdown";

test("count source separately from prose, including list items and inline names", () => {
  const doc = page(`# Title

One two
three \`four\` [five](a). Six seven.

- eight nine
- ten

~~~
[not prose](ignored)
~~~

| Foo | two |
|---|---|
| a | b |`);
  expect(doc.counts).toEqual({ lines: 15, words: 29, prose: 10, sentences: 4, long: 0 });
  expect(doc.links).toEqual(["a"]);
  expect(page("word ".repeat(30) + "word.\n").counts.long).toBe(1);
  expect(page("").counts.lines).toBe(0);
});

test("follow relative Markdown links and images, including directory indexes and duplicate headings", () => {
  const pages: Pages = new Map([
    ["README.md", page("# Home\n\n[Docs](docs/)")],
    ["docs/README.md", page("# Docs\n\n[Go](a%20b.md#foo-1) ![diagram](a.svg)")],
    ["docs/a b.md", page("# Foo\n\n## Foo!\n\n[up](../README.md#home) [web](https://example.com)")],
  ]);
  const files = new Set([...pages.keys(), "docs/a.svg"]);
  expect(check(pages, files)).toEqual({ errors: [], warnings: [] });
  files.delete("docs/a.svg");
  pages.set("docs/a b.md", page("# Foo\n\n### Gap\n\n[bad](missing.md)"));
  const { errors } = check(pages, files);
  expect(errors).toHaveLength(4);
  expect(errors.join()).toContain("missing heading a%20b.md#foo-1");
});

test("flag exact repetitions and disconnected pages for review, not automatic deletion", () => {
  const text = "# Title\n\nThis paragraph contains enough words to appear in the duplicate paragraph report.";
  const pages: Pages = new Map([["docs/README.md", page(text)], ["docs/lost.md", page(text)]]);
  const result = check(pages, new Set(pages.keys()));
  expect(result.errors).toEqual([]);
  expect(result.warnings).toHaveLength(2);
});

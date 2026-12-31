import { dirname, join, normalize } from "node:path";

const segmenter = new Intl.Segmenter("en", { granularity: "sentence" });
const words = (s: string) => s.match(/\S+/g)?.length ?? 0;

export function page(source: string) {
  const anchors = new Set<string>();
  const links: string[] = [], problems: string[] = [], paragraphs: string[] = [];
  let level = 0;
  const paragraph = (s: string) => {
    const text = s.replace(/\s+/g, " ").trim();
    if (text) paragraphs.push(text);
    return "";
  };
  Bun.markdown.render(source, {
    heading(text, meta) {
      if (meta.level > level + 1 || (level && meta.level === 1)) problems.push(`Unexpected H${meta.level}: ${text}`);
      level = meta.level;
      const slug = text.trim().toLowerCase().replace(/[^\p{L}\p{M}\p{N} _-]/gu, "").replaceAll(" ", "-");
      let id = slug;
      for (let i = 1; anchors.has(id); i++) id = `${slug}-${i}`;
      anchors.add(id);
      return "";
    },
    link(text, meta) { links.push(meta.href); return text; },
    image(_, meta) { links.push(meta.src); return ""; },
    code: () => "", table: () => "", paragraph, listItem: paragraph,
  }, { tables: true });
  if (!level) problems.push("Missing H1");
  const lengths = paragraphs.flatMap(p => Array.from(segmenter.segment(p), s => words(s.segment)));
  return { anchors, links, problems, paragraphs, counts: {
    lines: source.split("\n").length - Number(!source || source.endsWith("\n")), words: words(source),
    prose: lengths.reduce((n, size) => n + size, 0), sentences: lengths.length,
    long: lengths.filter(n => n > 30).length,
  } };
}

export type Pages = Map<string, ReturnType<typeof page>>;

export function check(pages: Pages, files: Set<string>) {
  const errors: string[] = [], warnings: string[] = [];
  const edges = new Map<string, string[]>(), seen = new Map<string, string>();
  for (const [path, doc] of pages) {
    const links: string[] = [];
    edges.set(path, links);
    for (const problem of doc.problems) errors.push(`${path}: ${problem}`);
    for (const p of doc.paragraphs) {
      if (words(p) < 12) continue;
      if (seen.has(p)) warnings.push(`${path}: repeated paragraph from ${seen.get(p)}: ${p.slice(0, 60)}…`);
      else seen.set(p, path);
    }
    for (const link of doc.links) {
      if (/^(?:[a-z][\w+.-]*:|\/\/)/i.test(link)) continue;
      const [url, fragment] = link.split("#");
      let file: string, anchor: string;
      try {
        file = decodeURIComponent(url.split("?")[0]);
        anchor = decodeURIComponent(fragment ?? "");
      } catch {
        errors.push(`${path}: malformed link ${link}`);
        continue;
      }
      let target = !file ? path : file.startsWith("/") ? normalize(file.slice(1)) : join(dirname(path), file);
      const directory = target.replace(/\/$/, "") + "/";
      if (!files.has(target) && files.has(directory + "README.md")) target = directory + "README.md";
      if (pages.has(target)) links.push(target);
      if (!files.has(target) && !files.has(directory)) errors.push(`${path}: missing target ${link}`);
      else if (anchor && pages.has(target) && !pages.get(target)!.anchors.has(anchor))
        errors.push(`${path}: missing heading ${link}`);
    }
  }
  const reachable = new Set(["README.md", "docs/README.md"]);
  for (const path of reachable) for (const link of edges.get(path) ?? []) reachable.add(link);
  for (const path of pages.keys()) if (path.startsWith("docs/") && !reachable.has(path)) warnings.push(`${path}: unreachable from either README`);
  return { errors, warnings };
}

import { blockOf } from "./changes.ts";

/** Elements whose text holds only inline content: a line break in their
 * text is a line break of the source. */
const INLINE_TEXT = "p, h1, h2, h3, h4, h5, h6, td, th";
const BLOCK_CHILD = "p, ul, ol, pre, blockquote, table, div, section, details, hr";
/** The line ends of markdown, which `data-sourcepos` counts: CRLF, CR and
 * LF. */
const LINE_END = /\r\n?|\n/;

/**
 * The line of the source at a point in a block that starts at line
 * `start`, with `newlines` line breaks in its text before the point. `kind`
 * says whether those line breaks are those of the source: in a code block
 * they are, after the fence line, if any; in a block that holds other
 * blocks, they are only the gaps between them.
 */
export function lineAt(
  start: number,
  newlines: number,
  kind: "inline" | "code" | "block",
  fenced: boolean,
): number {
  if (kind === "inline") return start + newlines;
  if (kind === "code") return start + newlines + (fenced ? 1 : 0);
  return start;
}

/** A child node of an element with a `data-sourcepos`: a block, such as
 * a nested list, or inline content, such as text or a link. */
export interface Child {
  block: boolean;
  text: string;
}

/**
 * How the line breaks before a point count in an element that holds
 * blocks, given its child nodes and the index of the one that holds the
 * point. comrak renders a tight list item with no `<p>`, so the text of
 * the item sits in the item, before its first block: there, a line break
 * is one of the source. In a gap between blocks, it is not.
 */
export function kindInBlock(children: Child[], at: number): "inline" | "block" {
  const first = children.findIndex((child) => child.block);
  if (first === -1) return "inline";
  const lead = children.slice(0, first);
  return at < first && lead.some((child) => child.text.trim() !== "") ? "inline" : "block";
}

/**
 * Whether the code block at `sourcepos` in `source` starts with a fence.
 * In a blockquote or a list item, its first line starts with their marks,
 * such as `> ` or `- `: the fence starts at the column of `sourcepos`.
 */
export function startsWithFence(source: string, sourcepos: string): boolean {
  const match = /^(\d+):(\d+)-/.exec(sourcepos);
  if (!match) return false;
  const line = source.split(LINE_END)[Number(match[1]) - 1] ?? "";
  return /^\s*(```|~~~)/.test(line.slice(Number(match[2]) - 1));
}

/** A quote, and the lines that it covers, such as `3-4` or `3`. */
export interface Quote {
  text: string;
  range: string;
}

/**
 * The text to paste into an agent: `path:from-to`, then the lines as a
 * markdown quote. Blank lines at either end are left out. Null if no line
 * is left.
 */
export function quoteText(path: string, source: string, from: number, to: number): Quote | null {
  // The quote ends its own lines with \n: a line of a CRLF file must not
  // keep its \r.
  const lines = source.split(LINE_END);
  let first = Math.max(from, 1);
  let last = Math.min(to, lines.length);
  while (first <= last && lines[first - 1]!.trim() === "") first++;
  while (last >= first && lines[last - 1]!.trim() === "") last--;
  if (first > last) return null;
  const quoted = lines.slice(first - 1, last).map((line) => (line ? `> ${line}` : ">"));
  const range = first === last ? `${first}` : `${first}-${last}`;
  // The blank line ends the quote, so the comment typed after it is not
  // part of it.
  return { text: `${path}:${range}\n${quoted.join("\n")}\n\n`, range };
}

/** The note of the status bar after a copy of the lines of `range`. */
export function copiedNote(range: string): string {
  const lines = range.includes("-") ? "lines" : "line";
  return `Copied ${lines} ${range.replace("-", "–")} as a quote`;
}

/** The deepest node at a point given as an element and a child index:
 * a triple click ends its selection so, at the start of the next block. */
function leaf(node: Node, offset: number, atEnd: boolean): [Node, number] {
  while (node instanceof Element && node.childNodes.length > 0) {
    if (atEnd && offset === 0) break;
    const index = atEnd ? offset - 1 : Math.min(offset, node.childNodes.length - 1);
    const child = node.childNodes[index]!;
    const past = atEnd || offset >= node.childNodes.length;
    node = child;
    offset = past ? (child instanceof Element ? child.childNodes.length : child.textContent!.length) : 0;
  }
  return [node, offset];
}

function childrenOf(element: Element): Child[] {
  return [...element.childNodes].map((child) => ({
    block: child instanceof Element && (child.matches(BLOCK_CHILD) || child.querySelector(BLOCK_CHILD) !== null),
    text: child.textContent ?? "",
  }));
}

/** The index of the child node of `element` that holds `node`. */
function childIndex(element: Element, node: Node): number {
  let child: Node | null = node;
  while (child && child.parentNode !== element) child = child.parentNode;
  return child ? [...element.childNodes].indexOf(child as ChildNode) : -1;
}

/** The line of the source at a point of the selection, or null outside
 * the rendered markdown. A point at the start of a block, at the end of
 * the selection, stands for the line before it. */
function pointLine(
  article: HTMLElement,
  [node, offset]: [Node, number],
  source: string,
  atEnd: boolean,
): number | null {
  const start = node instanceof Element ? node : node.parentElement;
  const element = start?.closest<HTMLElement>("[data-sourcepos]");
  if (!element || !article.contains(element)) return null;
  const block = blockOf(element.dataset.sourcepos!);
  if (!block) return null;
  const before = document.createRange();
  before.setStart(element, 0);
  before.setEnd(node, offset);
  const text = before.toString();
  if (atEnd && text === "") return block.start - 1;
  const newlines = text.split("\n").length - 1;
  const code = element.matches("pre");
  const inline = element.matches(INLINE_TEXT) || !element.querySelector(BLOCK_CHILD);
  const kind = code ? "code" : inline ? "inline" : kindInBlock(childrenOf(element), childIndex(element, node));
  const fenced = code && startsWithFence(source, element.dataset.sourcepos!);
  return Math.min(lineAt(block.start, newlines, kind, fenced), block.end);
}

/** The first and the last line of the blocks of `article`, or null if it
 * has no block. */
function articleLines(article: HTMLElement): { first: number; last: number } | null {
  let first = Infinity;
  let last = 0;
  for (const element of article.querySelectorAll<HTMLElement>("[data-sourcepos]")) {
    const block = blockOf(element.dataset.sourcepos!);
    if (!block) continue;
    first = Math.min(first, block.start);
    last = Math.max(last, block.end);
  }
  return last === 0 ? null : { first, last };
}

/** The quote of the lines that the selection in `article` covers, or null
 * if it covers no line of the source. A point after the article counts as
 * its last line: a triple click on the last block, or a drag past it, ends
 * the selection in the status bar. A point before it counts as its first
 * line. */
export function selectionQuote(article: HTMLElement, path: string, source: string): Quote | null {
  const selection = getSelection();
  if (!selection || selection.isCollapsed || selection.rangeCount === 0) return null;
  const range = selection.getRangeAt(0);
  const inside = document.createRange();
  inside.selectNodeContents(article);
  const start = inside.comparePoint(range.startContainer, range.startOffset);
  const end = inside.comparePoint(range.endContainer, range.endOffset);
  if (start > 0 || end < 0) return null;
  const edges = start < 0 || end > 0 ? articleLines(article) : null;
  const from =
    start < 0
      ? (edges?.first ?? null)
      : pointLine(article, leaf(range.startContainer, range.startOffset, false), source, false);
  const to =
    end > 0
      ? (edges?.last ?? null)
      : pointLine(article, leaf(range.endContainer, range.endOffset, true), source, true);
  if (from === null || to === null) return null;
  return quoteText(path, source, from, Math.max(from, to));
}

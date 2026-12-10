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

/** A character in a list of texts: the index of the text, and its index
 * in that text. */
export type At = [number, number];

/**
 * The first and the last character of `texts` that is not white space, or
 * null if there is none. An image counts as one character, U+FFFC. The
 * selection covers the lines of these two: a line break at either end of
 * it, as after a triple click or in a drag that starts right of the end of
 * a line, is not text of a line.
 */
export function contentEnds(texts: string[]): { first: At; last: At } | null {
  let first: At | null = null;
  let last: At | null = null;
  texts.forEach((text, index) => {
    const start = text.search(/\S/);
    if (start === -1) return;
    first ??= [index, start];
    last = [index, text.trimEnd().length - 1];
  });
  return first && last ? { first, last } : null;
}

/** A part of the text of the file that a range holds: a text node, or an
 * image as U+FFFC, and the offset in the node where the part starts. */
interface Piece {
  node: Node;
  offset: number;
  text: string;
}

/** The parts of the text of the file that `range` holds in `article`, in
 * order. Text that no element with a `data-sourcepos` holds, such as that
 * of an HTML block, has no line. */
function piecesOf(article: HTMLElement, range: Range): Piece[] {
  const pieces: Piece[] = [];
  const walker = document.createTreeWalker(article, NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const image = node instanceof HTMLImageElement;
    if (!(node instanceof Text) && !image) continue;
    if (range.comparePoint(node, 0) > 0) break;
    if (!range.intersectsNode(node) || !node.parentElement?.closest("[data-sourcepos]")) continue;
    if (image) {
      pieces.push({ node, offset: 0, text: "\uFFFC" });
      continue;
    }
    const text = node as Text;
    const start = text === range.startContainer ? range.startOffset : 0;
    const end = text === range.endContainer ? range.endOffset : text.length;
    pieces.push({ node, offset: start, text: text.data.slice(start, end) });
  }
  return pieces;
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

/** The line of the source of the character at `offset` in `node`, or of
 * the image `node`. */
function charLine(article: HTMLElement, node: Node, offset: number, source: string): number | null {
  const start = node instanceof Element ? node : node.parentElement;
  const element = start?.closest<HTMLElement>("[data-sourcepos]");
  if (!element || !article.contains(element)) return null;
  const block = blockOf(element.dataset.sourcepos!);
  if (!block) return null;
  const before = document.createRange();
  before.setStart(element, 0);
  before.setEnd(node, offset);
  const newlines = before.toString().split("\n").length - 1;
  const code = element.matches("pre");
  const inline = element.matches(INLINE_TEXT) || !element.querySelector(BLOCK_CHILD);
  const kind = code ? "code" : inline ? "inline" : kindInBlock(childrenOf(element), childIndex(element, node));
  const fenced = code && startsWithFence(source, element.dataset.sourcepos!);
  return Math.min(lineAt(block.start, newlines, kind, fenced), block.end);
}

/** The quote of the lines of the first and the last character of the
 * selection in `article`, or null if it holds no text of the file. Text
 * outside the article does not count: a triple click on the last block,
 * or a drag past it, ends the selection in the status bar. */
export function selectionQuote(article: HTMLElement, path: string, source: string): Quote | null {
  const selection = getSelection();
  if (!selection || selection.isCollapsed || selection.rangeCount === 0) return null;
  const pieces = piecesOf(article, selection.getRangeAt(0));
  const ends = contentEnds(pieces.map((piece) => piece.text));
  if (!ends) return null;
  const line = ([index, at]: At) => charLine(article, pieces[index]!.node, pieces[index]!.offset + at, source);
  const from = line(ends.first);
  const to = line(ends.last);
  if (from === null || to === null) return null;
  return quoteText(path, source, from, Math.max(from, to));
}

import { type Block, blockOf } from "./changes.ts";

/** Elements whose text does not keep the line breaks of the source: a code
 * span turns them into spaces, and the labels of a drawn diagram are not
 * its source. */
const NO_LINES = ".mdame-diagram, :not(pre) > code";

/** A quote, and the lines that it covers, such as `3-4` or `3`. */
export interface Quote {
  text: string;
  range: string;
}

/**
 * The text to paste into an agent: `path:from-to`, then the lines of
 * `source` as a markdown quote.
 */
export function quoteText(path: string, source: string, { start, end }: Block): Quote {
  // The line ends of markdown, which `data-sourcepos` counts. The quote
  // ends its own lines with \n: a line of a CRLF file must not keep its \r.
  const lines = source.split(/\r\n?|\n/).slice(start - 1, end);
  const quoted = lines.map((line) => (line ? `> ${line}` : ">"));
  const range = start === end ? `${start}` : `${start}-${end}`;
  // The blank line ends the quote, so the comment typed after it is not
  // part of it.
  return { text: `${path}:${range}\n${quoted.join("\n")}\n\n`, range };
}

/** The note of the status bar after a copy of the lines of `range`. */
export function copiedNote(range: string): string {
  const lines = range.includes("-") ? "lines" : "line";
  return `Copied ${lines} ${range.replace("-", "–")} as a quote`;
}

/** What a walk of the article meets: the number of the source line that it
 * has reached, where a `data-sourcepos` tells it, or a part of the text.
 * `lines` are those of its element, for a text without their line breaks. */
export type Step = number | { text: string; selected: boolean; lines?: Block };

/** The line breaks of `text`. */
function breaks(text: string): number {
  return text.split("\n").length - 1;
}

/**
 * The lines from the first selected character that is not white space to
 * the lowest one, or null if there is none: a line break at either end of
 * the selection, as after a triple click or in a drag that starts right of
 * the end of a line, is not text of a line. The text of a footnote comes
 * last in the article, so the lowest character may not be the last one.
 *
 * Between two known lines, each line break of the text is one of the
 * source. If the text lost some, as those in a raw HTML tag, the count ends
 * above the next known line: the selection then ends that much lower, so
 * that it holds each line that it can cover.
 */
export function selectedLines(steps: Step[]): Block | null {
  let found = null as Block | null;
  let line = 0;
  /** The line of the last selected character, if it comes after the last
   * known line. */
  let last: number | null = null;
  for (const step of steps) {
    if (typeof step === "number") {
      if (found && last !== null) found.end = Math.max(found.end, last + step - line);
      last = null;
      line = step;
      continue;
    }
    const { text, selected, lines } = step;
    if (selected && text.trim() !== "") {
      const start = lines?.start ?? line + breaks(text.slice(0, text.search(/\S/)));
      const end = lines?.end ?? line + breaks(text.trimEnd());
      found = { start: found?.start ?? start, end: Math.max(found?.end ?? end, end) };
      last = lines ? null : end;
    }
    line += breaks(text);
  }
  return found;
}

/** The steps of a walk of `article`, of which `range` is selected. Text that
 * no element with a `data-sourcepos` holds, such as that of an HTML block,
 * has no line. An image counts as a character. */
function stepsOf(article: HTMLElement, range: Range): Step[] {
  const steps: Step[] = [];
  // Followed here: `range.intersectsNode` counts the siblings of a node at
  // each call, and an article can have 30,000 blocks.
  let inside = range.comparePoint(article, 0) === 0;

  function walk(node: Node, known: boolean, whole?: Block) {
    if (node instanceof Text) {
      const from = node === range.startContainer ? range.startOffset : 0;
      const to = node === range.endContainer ? range.endOffset : node.length;
      const selected = inside || node === range.startContainer;
      inside = selected && node !== range.endContainer;
      // White space between two blocks is not of the source.
      if (!known || (node.data.trim() === "" && !node.parentElement!.closest("pre"))) return;
      steps.push(
        { text: node.data.slice(0, from), selected: false },
        { text: node.data.slice(from, to), selected, lines: whole },
        { text: node.data.slice(to), selected: false },
      );
      return;
    }
    if (!(node instanceof Element)) return;
    const lines = blockOf(node.getAttribute("data-sourcepos") ?? "");
    if (lines) {
      steps.push(lines.start);
      // Wholly before the selection, or after it.
      if (!inside && !node.contains(range.startContainer)) {
        steps.push(lines.end);
        return;
      }
      // A code block has more lines than its text if it starts with a fence.
      if (node.matches("pre") && lines.end - lines.start >= breaks(node.textContent!)) steps.push(lines.start + 1);
      known = true;
      if (node.matches(NO_LINES)) whole = lines;
    }
    if (known && node.matches("img")) steps.push({ text: "\uFFFC", selected: inside, lines: lines ?? undefined });
    [...node.childNodes, null].forEach((child, index) => {
      if (node === range.startContainer && index === range.startOffset) inside = true;
      if (node === range.endContainer && index === range.endOffset) inside = false;
      if (child) walk(child, known, whole);
    });
    // The last line of a heading of several lines is its underline.
    if (lines && node.matches("h1, h2") && lines.end > lines.start) steps.push(lines.end - 1);
    if (lines) steps.push(lines.end);
  }

  walk(article, false);
  return steps;
}

/** The quote of the lines that the selection covers in `article`, or null
 * if it holds no text of the file. Text outside the article does not
 * count: a triple click on the last block, or a drag past it, ends the
 * selection in the status bar. */
export function selectionQuote(article: HTMLElement, path: string, source: string): Quote | null {
  const selection = getSelection();
  if (!selection || selection.isCollapsed) return null;
  const lines = selectedLines(stepsOf(article, selection.getRangeAt(0)));
  return lines && quoteText(path, source, lines);
}

import { diff } from "@codemirror/merge";
import type { ChangeSpec } from "@codemirror/state";
import { encodeLines } from "./changes.ts";

/**
 * What the editor does when its file may have changed on disk. `disk` is
 * the version there, undefined when the file is gone, and `base` is the one
 * that the editor's text started from.
 */
export function reactToDisk(
  disk: string | undefined,
  base: string,
  dirty: boolean,
): "ignore" | "reload" | "notice" {
  // Our own save, or the same content written again.
  if (disk === base) return "ignore";
  return disk === undefined || dirty ? "notice" : "reload";
}

/**
 * The changes that turn `text` into `next`, only where the two differ, so
 * that the cursor and the scroll stay on the same text.
 */
export function reloadChanges(text: string, next: string): ChangeSpec[] {
  // The editor's text breaks lines with `\n` only: a `\r` inserted before
  // one would be a second line break.
  next = next.replace(/\r\n?/g, "\n");
  // Lines first, then characters inside the changed lines. Above about
  // 16 KB of changes, a character diff alone gives one change for the
  // whole text, and the cursor jumps.
  const linesA = text.split(/(?<=\n)/);
  const linesB = next.split(/(?<=\n)/);
  const encoded = encodeLines(linesA, linesB);
  if (!encoded) return charChanges(text, next, 0);
  const [a, b] = encoded;
  const startA = starts(linesA);
  const startB = starts(linesB);
  // A higher limit keeps the cursor across more changed lines. Timed on
  // texts up to 8 MB: at most 0.3 s with 5000, but 6 s with 20000.
  return diff(a, b, { scanLimit: 5000 }).flatMap((change) => {
    const from = startA[change.fromA];
    const to = startA[change.toA];
    return charChanges(text.slice(from, to), next.slice(startB[change.fromB], startB[change.toB]), from);
  });
}

/** The line break that a save writes back, since the editor's text uses
 * `\n` only: the more common one, so that one pasted line does not change
 * every line of the file. */
export function lineBreakOf(content: string): string {
  const crlf = content.split("\r\n").length - 1;
  const lf = content.split("\n").length - 1 - crlf;
  return crlf > lf ? "\r\n" : "\n";
}

function charChanges(text: string, next: string, offset: number): ChangeSpec[] {
  // The merge view's own limit: very different texts get a coarser diff
  // rather than a quadratic one.
  return diff(text, next, { scanLimit: 500 }).map((change) => ({
    from: offset + change.fromA,
    to: offset + change.toA,
    insert: next.slice(change.fromB, change.toB),
  }));
}

/** Where each line starts, then where the text ends. */
function starts(lines: string[]): number[] {
  const at = [0];
  for (const line of lines) at.push(at[at.length - 1] + line.length);
  return at;
}

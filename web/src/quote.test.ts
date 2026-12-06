import { expect, test } from "bun:test";
import { copiedNote, lineAt, quoteText } from "./quote.ts";

test("a line break counts as a line of the source only in inline text and code", () => {
  expect(lineAt(4, 2, "inline", false)).toBe(6);
  expect(lineAt(4, 2, "code", true)).toBe(7);
  expect(lineAt(4, 2, "code", false)).toBe(6);
  expect(lineAt(4, 2, "block", false)).toBe(4);
});

test("the quote names the lines and quotes each one", () => {
  const source = "# Plan\n\nStep one\nstep two\n\n- a\n";
  expect(quoteText("docs/plan.md", source, 3, 4)).toEqual({
    text: "docs/plan.md:3-4\n> Step one\n> step two\n\n",
    range: "3-4",
  });
  expect(quoteText("a.md", source, 1, 1)).toEqual({ text: "a.md:1\n> # Plan\n\n", range: "1" });
});

test("the quote leaves out blank lines at its ends, and keeps those inside", () => {
  const source = "a\n\nb\n\n";
  expect(quoteText("a.md", source, 0, 9)?.text).toBe("a.md:1-3\n> a\n>\n> b\n\n");
  expect(quoteText("a.md", source, 2, 2)).toBeNull();
});

test("the note says line for one line, and lines for more", () => {
  expect(copiedNote("9")).toBe("Copied line 9 as a quote");
  expect(copiedNote("9-12")).toBe("Copied lines 9–12 as a quote");
});

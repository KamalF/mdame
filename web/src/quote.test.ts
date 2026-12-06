import { expect, test } from "bun:test";
import { copiedNote, lineAt, quoteText, startsWithFence } from "./quote.ts";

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

test("a fence starts at the column of the code block, after the marks of a blockquote or a list item", () => {
  expect(startsWithFence("```js\na();\n```", "1:1-3:3")).toBe(true);
  expect(startsWithFence("Text.\n\n  ~~~\n  a();\n  ~~~", "3:3-5:5")).toBe(true);
  const quoted = "> ```js\n> a();\n> ```";
  expect(startsWithFence(quoted, "1:3-3:5")).toBe(true);
  expect(startsWithFence(quoted, "1:1-3:5")).toBe(false);
  expect(startsWithFence("- ```sh\n  a\n  ```", "1:3-3:5")).toBe(true);
  expect(startsWithFence("1. ~~~\n   a\n   ~~~", "1:4-3:6")).toBe(true);
});

test("an indented code block has no fence", () => {
  expect(startsWithFence("    a();\n    b();", "1:1-2:8")).toBe(false);
  expect(startsWithFence(">     a();", "1:3-1:10")).toBe(false);
  expect(startsWithFence("a", "nonsense")).toBe(false);
});

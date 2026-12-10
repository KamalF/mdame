import { expect, test } from "bun:test";
import { contentEnds, copiedNote, kindInBlock, lineAt, quoteText, startsWithFence } from "./quote.ts";

test("a line break at either end of the selection is not text of a line", () => {
  // A triple click on `const b = 2;`: the selection holds its line break.
  expect(contentEnds(["const b = 2;\n"])).toEqual({ first: [0, 0], last: [0, 11] });
  // A drag that starts right of the end of a line: the first text node of
  // the selection holds none of it, then a line break.
  expect(contentEnds(["", "\nconst b = 2;\nconst c = 3;"])).toEqual({ first: [1, 1], last: [1, 25] });
  // A drag from the right of a paragraph: the gap between the blocks.
  expect(contentEnds(["", "\n", "Second.\nLine two."])).toEqual({ first: [2, 0], last: [2, 16] });
});

test("a selection of white space alone holds no text", () => {
  expect(contentEnds(["\n", "", "  \n"])).toBeNull();
  expect(contentEnds([])).toBeNull();
});

test("an image counts as a character", () => {
  expect(contentEnds(["\n", "\uFFFC", "\n"])).toEqual({ first: [1, 0], last: [1, 0] });
  expect(contentEnds(["Some text\n", "\uFFFC"])).toEqual({ first: [0, 0], last: [1, 0] });
});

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

test("a file with CRLF or CR line ends gives a quote with LF line ends only", () => {
  for (const end of ["\r\n", "\r"]) {
    const source = ["# Plan", "", "Step one", "", "step two", ""].join(end);
    expect(quoteText("a.md", source, 3, 5)).toEqual({
      text: "a.md:3-5\n> Step one\n>\n> step two\n\n",
      range: "3-5",
    });
    expect(startsWithFence(["- a", "", "  ```", "  x", "  ```"].join(end), "3:3-5:5")).toBe(true);
  }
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

test("the text of a tight list item, before its nested block, is inline text", () => {
  // <li>a\na2\n<ul>…</ul>\n</li>, as comrak renders `- a\n  a2\n  - b`.
  const tight = [
    { block: false, text: "a\na2\n" },
    { block: true, text: "b\n" },
    { block: false, text: "\n" },
  ];
  expect(kindInBlock(tight, 0)).toBe("inline");
  expect(kindInBlock(tight, 2)).toBe("block");
  // A task item: the checkbox, then the text.
  const task = [{ block: false, text: "" }, { block: false, text: " a\na2\n" }, { block: true, text: "b" }];
  expect(kindInBlock(task, 1)).toBe("inline");
});

test("a gap between blocks counts no line break", () => {
  // <li>\n<p>a</p>\n<ul>…</ul>\n</li>, as comrak renders a loose item.
  const loose = [
    { block: false, text: "\n" },
    { block: true, text: "a" },
    { block: false, text: "\n" },
    { block: true, text: "b\n" },
  ];
  expect(kindInBlock(loose, 0)).toBe("block");
  expect(kindInBlock(loose, 2)).toBe("block");
  expect(kindInBlock([{ block: false, text: "a\nb" }], 0)).toBe("inline");
});

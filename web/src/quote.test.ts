import { expect, test } from "bun:test";
import { copiedNote, quoteText, selectedLines, type Step } from "./quote.ts";

const text = (text: string): Step => ({ text, selected: false });
const selected = (text: string): Step => ({ text, selected: true });

test("each line break of the text is a line of the source", () => {
  // A paragraph on lines 3 to 5.
  expect(selectedLines([3, text("a\n"), selected("b\nc"), 5])).toEqual({ start: 4, end: 5 });
  expect(selectedLines([3, selected("a"), text("\nb\nc"), 5])).toEqual({ start: 3, end: 3 });
});

test("a line break at either end of the selection is not text of a line", () => {
  // A triple click on the second line of a code block on lines 1 to 5.
  expect(selectedLines([2, text("a\n"), selected("b\n"), text("c\n"), 5])).toEqual({ start: 3, end: 3 });
  // A drag that starts right of the end of a line: the first text node of
  // the selection holds none of it, then a line break.
  expect(selectedLines([2, text("a"), selected(""), selected("\nb\nc"), text("\n"), 5])).toEqual({ start: 3, end: 4 });
  // A drag from the right of a paragraph on line 1 to the next one.
  expect(selectedLines([1, text("a"), selected(""), 1, 3, selected("b"), 3])).toEqual({ start: 3, end: 3 });
});

test("a selection of white space alone holds no text", () => {
  expect(selectedLines([1, text("a"), selected("\n  "), 1])).toBeNull();
  expect(selectedLines([])).toBeNull();
});

test("a known line corrects the count", () => {
  // After an image whose alt text spans lines 1 and 2.
  const image: Step = { text: "\uFFFC", selected: true, lines: { start: 1, end: 2 } };
  expect(selectedLines([1, text("a "), 1, image, 2, text(" b\nc"), 3])).toEqual({ start: 1, end: 2 });
  expect(selectedLines([1, text("a "), 1, { ...image, selected: false }, 2, text(" b\n"), selected("c"), 3])).toEqual({ start: 3, end: 3 });
});

test("a text without its line breaks counts for each line of its element", () => {
  // A code span on lines 3 and 4.
  const span: Step = { text: "a b", selected: true, lines: { start: 3, end: 4 } };
  expect(selectedLines([3, text("Run "), 3, span, 4, text(" then\nstop"), 5])).toEqual({ start: 3, end: 4 });
});

test("a footnote at the end of the article can be on a line above", () => {
  // The title on line 1, text on line 9, and the text of a note on line 5.
  expect(selectedLines([1, text("Title"), 1, 9, selected("Third"), 9, 5, selected("Note"), 5])).toEqual({ start: 9, end: 9 });
  expect(selectedLines([1, selected("Title"), 1, 9, selected("Third"), 9, 5, selected("Note"), 5])).toEqual({ start: 1, end: 9 });
});

test("where the text lost a line break, the selection ends lower", () => {
  // A raw tag on lines 1 and 2, then text on lines 2 and 3.
  expect(selectedLines([1, text("a tag b\n"), selected("c"), 3])).toEqual({ start: 2, end: 3 });
});

test("the quote names the lines and quotes each one", () => {
  const source = "# Plan\n\nStep one\n\nstep two\n";
  expect(quoteText("docs/plan.md", source, { start: 3, end: 5 })).toEqual({
    text: "docs/plan.md:3-5\n> Step one\n>\n> step two\n\n",
    range: "3-5",
  });
  expect(quoteText("a.md", source, { start: 1, end: 1 })).toEqual({ text: "a.md:1\n> # Plan\n\n", range: "1" });
});

test("a file with CRLF or CR line ends gives a quote with LF line ends only", () => {
  for (const end of ["\r\n", "\r"]) {
    const source = ["# Plan", "", "Step one", "", "step two", ""].join(end);
    expect(quoteText("a.md", source, { start: 3, end: 5 }).text).toBe("a.md:3-5\n> Step one\n>\n> step two\n\n");
  }
});

test("the note says line for one line, and lines for more", () => {
  expect(copiedNote("9")).toBe("Copied line 9 as a quote");
  expect(copiedNote("9-12")).toBe("Copied lines 9–12 as a quote");
});

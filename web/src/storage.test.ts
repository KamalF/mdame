import { afterEach, expect, test } from "bun:test";
import { choice } from "./storage.ts";

const stored = new Map<string, string>();
let full = false;
globalThis.localStorage = {
  getItem: (key: string) => stored.get(key) ?? null,
  setItem: (key: string, value: string) => {
    if (full) throw new Error("QuotaExceededError");
    stored.set(key, value);
  },
} as unknown as Storage;
afterEach(() => {
  stored.clear();
  full = false;
});

test("a choice is applied and stored", () => {
  const applied: string[] = [];
  const width = choice("width", ["default", "wide"], (value) => applied.push(value));
  expect(width.current()).toBe("default");
  width.choose("wide");
  expect(stored.get("width")).toBe('"wide"');
  expect(width.current()).toBe("wide");
  width.show();
  expect(applied).toEqual(["wide", "wide"]);
});

test("an unknown stored value gives the first", () => {
  const outline = choice("outline", [true, false], () => {});
  for (const value of ["huge", 80, {}, null]) {
    stored.set("outline", JSON.stringify(value));
    expect(outline.current()).toBe(true);
  }
  stored.set("outline", "false");
  expect(outline.current()).toBe(false);
});

test("a choice that the browser refuses to store holds until the next load", () => {
  full = true;
  const outline = choice("outline", [true, false], () => {});
  outline.choose(false);
  expect(outline.current()).toBe(false);
});

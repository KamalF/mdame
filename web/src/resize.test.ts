import { expect, test } from "bun:test";
import { clamp } from "./resize.ts";

test("clamp keeps a size between its limits", () => {
  expect(clamp(100, 180, 480)).toBe(180);
  expect(clamp(300, 180, 480)).toBe(300);
  expect(clamp(900, 180, 480)).toBe(480);
});

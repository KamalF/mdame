import { choice } from "./storage.ts";

/** The font of the content. Mono is a class on `<html>`, which `base.css`
 * reads. */
export const fontChoice = choice("mdame:font", ["default", "mono"], (font) => {
  document.documentElement.classList.toggle("mdame-mono", font === "mono");
});

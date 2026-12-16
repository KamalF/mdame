import { choice } from "./storage.ts";

/** The width of the content. It sets `--content-width` on `<html>`, over
 * the one of the theme, which applies with Default. */
export const widthChoice = choice("mdame:width", ["default", "wide", "full"], (width) => {
  const value = { default: "", wide: "80ch", full: "none" }[width];
  document.documentElement.style.setProperty("--content-width", value);
});

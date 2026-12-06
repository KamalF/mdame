import { icon, iconButton } from "./icons.ts";

interface CopyOptions {
  label: string;
  iconName: string;
  text: () => string | Promise<string>;
}

export function copyButton(options: CopyOptions): HTMLButtonElement {
  const button = iconButton(options.label, options.iconName, () => copy(button, options));
  return button;
}

/** Copies `text()`, and shows a check on `button`, or a cross on failure,
 * for a moment. */
export async function copy(button: HTMLElement, { label, iconName, text }: CopyOptions) {
  try {
    await writeClipboard(text());
    button.replaceChildren(icon("check"));
  } catch {
    button.replaceChildren(icon("cross"));
    button.title = copyFailure();
  }
  setTimeout(() => {
    button.replaceChildren(icon(iconName));
    button.title = label;
  }, 1200);
}

/** Why a copy failed. The clipboard API exists only on secure pages:
 * localhost, not a LAN address. */
export function copyFailure(): string {
  return isSecureContext ? "Copy failed" : "Copy failed: the clipboard works only through localhost";
}

/** Safari refuses a write that starts after the click's turn, such as one
 * after a fetch. A `ClipboardItem` takes the promise during that turn. */
export async function writeClipboard(text: string | Promise<string>) {
  if (typeof text === "string" || typeof ClipboardItem === "undefined") {
    await navigator.clipboard.writeText(await text);
    return;
  }
  const blob = text.then((value) => new Blob([value], { type: "text/plain" }));
  await navigator.clipboard.write([new ClipboardItem({ "text/plain": blob })]);
}

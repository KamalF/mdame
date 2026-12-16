import { api, type ApiError, isBusy } from "./api.ts";
import { watchLayout } from "./layout.ts";
import { serial } from "./serial.ts";
import { articleFor, message, morphInto, prepare } from "./view.ts";

/** Typing pauses shorter than this share one render. */
const DELAY = 150;

/** The server's `RENDER_LIMIT`: it renders no text over 1 MB, in UTF-8. */
export const RENDER_LIMIT = 1024 * 1024;

const encoder = new TextEncoder();

/** Whether the server would answer `text` with its notice: a request of
 * up to 8 MB at each typing pause, for one line. */
export function overRenderLimit(text: string): boolean {
  // A UTF-16 unit takes 1 to 3 bytes.
  if (text.length > RENDER_LIMIT) return true;
  return text.length * 3 > RENDER_LIMIT && encoder.encode(text).length > RENDER_LIMIT;
}

/** The preview of `content`, or null when mdame is busy rendering other
 * files and `keep`: the preview keeps its last render, and the next change
 * asks again. */
async function render(path: string, content: string, keep: boolean): Promise<HTMLElement | null> {
  if (overRenderLimit(content)) {
    // The same notice as `document::preview`.
    return articleFor('<p class="mdame-notice">This file is over 1 MB, too large to preview.</p>');
  }
  try {
    const { html } = await api<{ html: string }>("POST", "/api/render", { path, content });
    return articleFor(html);
  } catch (error) {
    if (keep && isBusy(error)) return null;
    const article = document.createElement("article");
    article.className = "mdame-document";
    message(article, (error as ApiError).message);
    return article;
  }
}

let timer: ReturnType<typeof setTimeout> | undefined;
let target: HTMLElement | null = null;
let rendered = () => {};

/**
 * The server cannot stop a render, and a crafted file can take an hour:
 * a tab runs one render at a time, and the newest text waits for it.
 */
const queue = serial(reportError);
let next: { el: HTMLElement; path: string; content: string } | null = null;

/** Calls `listener` after each render: the preview's height may have changed. */
export function onRender(listener: () => void) {
  rendered = listener;
}

/** Renders `content` into `el` now, as the view would show it at `path`. */
export function show(el: HTMLElement, path: string, content: string) {
  clearTimeout(timer);
  target = el;
  next = { el, path, content };
  queue("render", async () => {
    if (!next) return;
    const { el, path, content } = next;
    next = null;
    const shown = el.querySelector<HTMLElement>(":scope > article") ?? undefined;
    const article = await render(path, content, shown !== undefined);
    if (!article) return;
    const change = await prepare(article, shown);
    if (target !== el) return;
    if (shown) morphInto(shown, article, change);
    else {
      el.replaceChildren(article);
      watchLayout(article);
    }
    rendered();
  });
}

/** Renders `content` once typing pauses. Does nothing before `show` gives
 * a target. */
export function update(path: string, content: () => string) {
  const el = target;
  if (!el) return;
  clearTimeout(timer);
  timer = setTimeout(() => show(el, path, content()), DELAY);
}

export function stop() {
  clearTimeout(timer);
  target = null;
  next = null;
}

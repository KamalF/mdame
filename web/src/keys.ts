const TYPING = "input, textarea, select, [contenteditable], .cm-editor";

/**
 * Shortcuts never fire while typing in a field, or with Ctrl, Alt or Meta
 * held. Shift is allowed: some layouts need it to type `/`.
 */
export function shouldHandle(event: KeyboardEvent): boolean {
  if (event.ctrlKey || event.altKey || event.metaKey || event.defaultPrevented) return false;
  return !(event.target as Element | null)?.closest?.(TYPING);
}

/** A click with no modifier: the others open a new tab or window. */
export function isPlainClick(event: MouseEvent): boolean {
  return !(event.ctrlKey || event.metaKey || event.shiftKey || event.button !== 0);
}

/** The actions of `bindKeys`. Their keys come from the `[keys]` table of
 * `config.toml`, through `/api/state`. The shortcut help lists each one. */
export const ACTIONS = [
  "edit",
  "revisions",
  "new_file",
  "quote",
  "search",
  "filter",
  "sidebar",
  "help",
] as const;
export type Action = (typeof ACTIONS)[number];
export type Bindings = Record<Action, string[]>;

let bindings: Bindings | undefined;

export function setBindings(keys: Bindings) {
  bindings = keys;
}

/** The bindings that `/api/state` gave. */
export function currentBindings(): Bindings {
  return bindings!;
}

/** The first key of `action`, to name it in a tooltip or a note. */
export function firstKey(action: Action): string {
  return bindings?.[action]?.[0] ?? "";
}

/** `label`, with the first key of `action`, as a tooltip. */
export function hint(label: string, action: Action): string {
  const key = firstKey(action);
  return key ? `${label} (${key})` : label;
}

/** The handler of each key. */
export function keyMap(handlers: Record<Action, () => void>, keys: Bindings) {
  const map = new Map<string, () => void>();
  for (const action of ACTIONS) for (const key of keys[action] ?? []) map.set(key, handlers[action]);
  return map;
}

export function bindKeys(handlers: Record<Action, () => void>) {
  const map = keyMap(handlers, currentBindings());
  addEventListener("keydown", (event: KeyboardEvent) => {
    const handler = map.get(event.key);
    if (!handler || !shouldHandle(event)) return;
    if (document.querySelector("dialog[open]")) return;
    event.preventDefault();
    handler();
  });
}

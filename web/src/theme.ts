import { api, type State } from "./api.ts";
import { statusMenu } from "./dialogs.ts";
import { fontChoice } from "./font.ts";
import { icon, iconButton } from "./icons.ts";
import { layout } from "./layout.ts";
import { outlineChoice } from "./outline.ts";
import { spellcheckChoice } from "./spellcheck.ts";
import { type Choice, load, store } from "./storage.ts";
import { apply, KEY } from "./stylesheets.ts";
import { chooseVim, vimOn } from "./vim.ts";
import { widthChoice } from "./width.ts";

/** The stored theme if mdame knows it, or null for the system's. */
export function chosen(stored: unknown, known: readonly string[]): string | null {
  return typeof stored === "string" && known.includes(stored) ? stored : null;
}

function choose(theme: string | null) {
  store(KEY, theme);
  apply();
}

function capitalize(word: string): string {
  return word[0].toUpperCase() + word.slice(1);
}

/** The menu names of the built-in themes, whose files are in `web/themes`.
 * A user theme shows its file name. */
const LABELS: Record<string, string> = {
  light: "Light",
  dark: "Dark",
  "catppuccin-latte": "Catppuccin Latte",
  "catppuccin-frappe": "Catppuccin Frappé",
  "catppuccin-macchiato": "Catppuccin Macchiato",
  "catppuccin-mocha": "Catppuccin Mocha",
  "minimal-light": "Minimal Light",
  "minimal-dark": "Minimal Dark",
};

export function label(theme: string): string {
  // A user theme may be named `constructor`.
  return Object.hasOwn(LABELS, theme) ? LABELS[theme] : theme;
}

/** The View options button of the status bar: its menu holds the theme,
 * with the user `themes`, the font and the width of the content, the
 * outline, the spellcheck and vim mode. The last two act on the editor
 * only, which a `readOnly` mdame never opens. */
export function themeButton(themes: readonly string[], readOnly: boolean): HTMLElement {
  // As the menu's invoker, the button is outside its light dismiss: a click
  // on it closes the open menu rather than opening it again.
  const button = iconButton("View options", "palette", () => {});
  const menu = statusMenu(button, () => {
    render();
    // The server reads the themes folder again: a new theme shows now.
    api<State>("GET", "/api/state").then(
      ({ themes }) => {
        const changed = themes.join("\n") !== known.join("\n");
        known = themes;
        // Deleted since it was chosen: the page follows the menu, which
        // marks System.
        const stored = load<unknown>(KEY, null);
        if (stored !== null && chosen(stored, themes) === null) choose(null);
        if (changed && menu.matches(":popover-open")) render();
      },
      () => {},
    );
  });
  button.popoverTargetElement = menu;
  let known = themes;

  function item(text: string, pressed: boolean, onChoose: () => void) {
    const element = document.createElement("button");
    element.setAttribute("aria-pressed", String(pressed));
    element.append(icon("check"), text);
    element.addEventListener("click", () => {
      onChoose();
      // For the outline and the width. From Full, the margin of the outline
      // keeps the width of the article, so the observer sees no change.
      layout();
      menu.hidePopover();
      button.focus();
    });
    return element;
  }

  function items(choice: Choice<string>) {
    const current = choice.current();
    return choice.values.map((value) =>
      item(capitalize(value), value === current, () => choice.choose(value)),
    );
  }

  function toggle(text: string, choice: Choice<boolean>) {
    const on = choice.current();
    return item(text, on, () => choice.choose(!on));
  }

  function heading(text: string) {
    const element = document.createElement("div");
    element.className = "mdame-menu-label";
    element.textContent = text;
    return element;
  }

  function render() {
    const current = chosen(load(KEY, null), known);
    menu.replaceChildren(
      heading("Theme"),
      ...[null, ...known].map((theme) =>
        item(theme === null ? "System" : label(theme), theme === current, () => choose(theme)),
      ),
      heading("Font"),
      ...items(fontChoice),
      heading("Width"),
      ...items(widthChoice),
      heading("Show"),
      toggle("Outline", outlineChoice),
      ...(readOnly
        ? []
        : [
            toggle("Spellcheck", spellcheckChoice),
            item("Vim keys", vimOn(), () => chooseVim(!vimOn())),
          ]),
    );
  }

  const wrapper = document.createElement("span");
  wrapper.append(button, menu);
  return wrapper;
}

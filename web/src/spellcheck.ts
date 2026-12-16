import { Compartment, type Extension } from "@codemirror/state";
import { EditorView, ViewPlugin } from "@codemirror/view";
import { choice } from "./storage.ts";

const compartment = new Compartment();
const views = new Set<EditorView>();

/** On, unless the user turned it off. */
export const spellcheckChoice = choice("mdame:spellcheck", [true, false], (on) => {
  for (const view of views) view.dispatch({ effects: compartment.reconfigure(attribute(on)) });
});

/** CodeMirror turns the browser's spellcheck off by default. */
function attribute(on: boolean): Extension {
  return EditorView.contentAttributes.of({ spellcheck: String(on) });
}

/** The extension of an editor, whose spellcheck follows the choice. */
export function spellcheck(): Extension {
  return [
    compartment.of(attribute(spellcheckChoice.current())),
    ViewPlugin.define((view) => {
      views.add(view);
      return { destroy: () => views.delete(view) };
    }),
  ];
}

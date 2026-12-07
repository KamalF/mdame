import type { State } from "./api.ts";
import { ACTIONS } from "./keys.ts";

/** Why the page must reload for `state`, the answer of a mdame that may
 * have restarted, if it must: the page reads the folder, `--read-only`
 * and the keys of `shown` only at its load. Null if it need not. */
export function reloadReason(shown: State, state: State): string | null {
  if (state.workspace.root !== shown.workspace.root) return "mdame now shows another folder";
  const sameKeys = ACTIONS.every((action) => JSON.stringify(state.keys[action]) === JSON.stringify(shown.keys[action]));
  if (state.read_only !== shown.read_only || !sameKeys) return "mdame now runs with other options";
  return null;
}

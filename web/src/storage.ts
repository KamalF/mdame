// Storage can be missing or full (private windows, blocked site data); the
// page then works without memory.
export function load<T>(key: string, fallback: T): T {
  try {
    const value = localStorage.getItem(key);
    return value === null ? fallback : JSON.parse(value);
  } catch {
    return fallback;
  }
}

export function store(key: string, value: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {}
}

/** A choice of View options, which the browser stores. */
export interface Choice<T> {
  values: readonly T[];
  current(): T;
  /** Applies the stored value, as the page loads. */
  show(): void;
  choose(value: T): void;
}

/** The choice stored under `key`: the first of `values` if the browser
 * stores none, or one that mdame does not know. `apply` shows a value. */
export function choice<const T>(
  key: string,
  values: readonly T[],
  apply: (value: T) => void,
): Choice<T> {
  // Kept here as well: the browser may refuse to store it.
  let last = values[0];
  const current = () => {
    const stored = load<unknown>(key, last);
    return values.find((value) => value === stored) ?? values[0];
  };
  return {
    values,
    current,
    show: () => apply(current()),
    choose: (value) => {
      last = value;
      store(key, value);
      apply(value);
    },
  };
}

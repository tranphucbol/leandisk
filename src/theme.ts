import { useCallback, useState, useSyncExternalStore } from "react";
import index from "../design/themes/index.json";

export interface ThemeEntry {
  id: string;
  name: string;
  variant: "light" | "dark";
}

export const THEMES: ThemeEntry[] = index.map(({ id, name, variant }) => ({
  id,
  name,
  variant: variant === "dark" ? "dark" : "light",
}));

/** "system" sets no data-theme, so tokens.css follows macOS between leandisk-light and leandisk-dark. */
export const SYSTEM_THEME = "system";
const STORAGE_KEY = "leandisk.theme";

function savedTheme(): string {
  const saved = localStorage.getItem(STORAGE_KEY);
  return saved && THEMES.some((t) => t.id === saved) ? saved : SYSTEM_THEME;
}

function applyTheme(choice: string) {
  const root = document.documentElement;
  if (choice === SYSTEM_THEME) delete root.dataset.theme;
  else root.dataset.theme = choice;
  localStorage.setItem(STORAGE_KEY, choice);
}

const darkQuery = matchMedia("(prefers-color-scheme: dark)");
const subscribeDark = (changed: () => void) => {
  darkQuery.addEventListener("change", changed);
  return () => darkQuery.removeEventListener("change", changed);
};
const systemDark = () => darkQuery.matches;

/**
 * The chosen theme, remembered between launches, and a key that changes whenever the resolved
 * colours do (a new choice, or macOS switching appearance under "system"), so charts that read
 * colours from CSS can redraw.
 */
export function useTheme(): [string, (choice: string) => void, string] {
  const [choice, setChoice] = useState(() => {
    const saved = savedTheme();
    applyTheme(saved);
    return saved;
  });
  const dark = useSyncExternalStore(subscribeDark, systemDark);
  const choose = useCallback((next: string) => {
    applyTheme(next);
    setChoice(next);
  }, []);
  return [choice, choose, `${choice}:${dark ? "dark" : "light"}`];
}

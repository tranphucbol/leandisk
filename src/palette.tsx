import { useLayoutEffect, useMemo, useRef, useState } from "react";

/** Rows the palette shows at once; the rest scroll. */
const MAX_PALETTE_ROWS = 8;

export interface Action {
  id: string;
  title: string;
  /** A muted word before the title that groups it: Scan, View, Theme. */
  group?: string;
  hint?: string;
  run: () => void;
}

/** Every letter of the query, in order, somewhere in the text; earlier and tighter matches rank first. */
function score(text: string, query: string): number | null {
  const t = text.toLowerCase();
  let at = -1;
  let first = -1;
  for (const ch of query.toLowerCase()) {
    if (ch === " ") continue;
    at = t.indexOf(ch, at + 1);
    if (at < 0) return null;
    if (first < 0) first = at;
  }
  return first + (at - first);
}

/** `⌘K`: every action of the window behind one field. */
export function Palette({ actions, onClose }: { actions: Action[]; onClose: () => void }) {
  const [query, setQuery] = useState("");
  const [index, setIndex] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => input.current?.focus(), []);

  const shown = useMemo(() => {
    const q = query.trim();
    if (!q) return actions;
    return actions
      .flatMap((a) => {
        const s = score(`${a.group ?? ""} ${a.title}`, q);
        return s === null ? [] : [{ a, s }];
      })
      .sort((x, y) => x.s - y.s)
      .map((x) => x.a);
  }, [actions, query]);
  const at = Math.min(index, Math.max(shown.length - 1, 0));

  useLayoutEffect(() => {
    list.current?.querySelector<HTMLElement>(`[data-i="${at}"]`)?.scrollIntoView({ block: "nearest" });
  }, [at]);

  const run = (a: Action | undefined) => {
    if (!a) return;
    onClose();
    a.run();
  };

  return (
    <div className="scrim clear" onMouseDown={onClose}>
      <div
        className="palette"
        role="dialog"
        aria-label="Commands"
        onMouseDown={(e) => e.stopPropagation()}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown" || e.key === "ArrowUp") {
            e.preventDefault();
            e.stopPropagation();
            const n = shown.length;
            if (n) setIndex((at + (e.key === "ArrowDown" ? 1 : n - 1)) % n);
          } else if (e.key === "Enter") {
            e.preventDefault();
            e.stopPropagation();
            run(shown[at]);
          }
        }}
      >
        <input
          ref={input}
          className="pal-q"
          placeholder="Scan, go to a view, change the theme…"
          aria-label="Command"
          spellCheck={false}
          autoCorrect="off"
          value={query}
          onChange={(e) => {
            setQuery(e.target.value);
            setIndex(0);
          }}
        />
        <div
          className="pal-list"
          ref={list}
          role="listbox"
          style={{ maxHeight: `calc(${MAX_PALETTE_ROWS} * var(--row-h))` }}
        >
          {shown.length === 0 ? <div className="pal-none">No command matches</div> : null}
          {shown.map((a, i) => (
            <button
              key={a.id}
              data-i={i}
              role="option"
              aria-selected={i === at}
              onMouseMove={() => i !== at && setIndex(i)}
              onClick={() => run(a)}
            >
              {a.group ? <span className="g">{a.group}</span> : null}
              <span className="t">{a.title}</span>
              {a.hint ? <kbd>{a.hint}</kbd> : null}
            </button>
          ))}
        </div>
      </div>
    </div>
  );
}

import { useLayoutEffect, useRef, useState, type RefObject } from "react";
import type { Hues, Palette } from "./colour";
import type { Item, VNode } from "./tree";

/** The three ways to draw a folder; largest files and search are list filters on top of them. */
export type ViewName = "list" | "map" | "rings";

/** The lists that replace the view: the scan's largest files, or what tools can make again. */
export type Lens = "files" | "builds";

/** What every view needs from the window: the basket, the selection, the pointer and navigation. */
export interface Ctx {
  home: string;
  pal: Palette;
  hues: Hues | null;
  root: VNode | null;
  basket: Map<number, Item>;
  covered: (path: string) => Item | undefined;
  locked: (path: string) => boolean;
  toggle: (item: Item) => void;
  sel: Item | null;
  select: (item: Item | null) => void;
  hoverId: number | null;
  hover: (item: Item | null, at?: { x: number; y: number }) => void;
  menu: (item: Item, at: { x: number; y: number }) => void;
  zoom: (id: number) => void;
  up: () => void;
  reveal: (path: string) => void;
}

/** The size of an element, kept current as the window resizes. */
export function useBox<T extends HTMLElement>(): [RefObject<T | null>, { w: number; h: number }] {
  const ref = useRef<T>(null);
  const [box, setBox] = useState({ w: 0, h: 0 });
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const ro = new ResizeObserver(([e]) => {
      const { width, height } = e.contentRect;
      setBox((b) =>
        b.w === Math.round(width) && b.h === Math.round(height) ? b : { w: Math.round(width), h: Math.round(height) },
      );
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  return [ref, box];
}

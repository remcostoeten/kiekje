import { useEffect, useLayoutEffect, useRef, useState, type RefObject } from "react";

const TIMING = { duration: 280, easing: "cubic-bezier(0.23, 1, 0.32, 1)" };
const useBrowserLayoutEffect = typeof window === "undefined" ? useEffect : useLayoutEffect;

type Snapshot = Record<"box" | "action" | "rest", DOMRect>;

function isStill() {
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

export function useCommandMorph(active: string) {
  const box = useRef<HTMLSpanElement>(null);
  const action = useRef<HTMLDivElement>(null);
  const rest = useRef<HTMLDivElement>(null);
  const before = useRef<Snapshot | null>(null);
  const running = useRef<Animation[]>([]);

  function capture() {
    if (!box.current || !action.current || !rest.current) return;
    before.current = {
      box: box.current.getBoundingClientRect(),
      action: action.current.getBoundingClientRect(),
      rest: rest.current.getBoundingClientRect(),
    };
  }

  useBrowserLayoutEffect(() => {
    const from = before.current;
    before.current = null;
    running.current.forEach((animation) => animation.cancel());
    if (!from || !box.current || !action.current || !rest.current || isStill()) return;
    const frame = box.current.getBoundingClientRect();
    const button = action.current.getBoundingClientRect();
    const below = rest.current.getBoundingClientRect();
    const inset = [
      from.box.top - frame.top,
      frame.right - from.box.right,
      frame.bottom - from.box.bottom,
      from.box.left - frame.left,
    ];
    running.current = [
      box.current.animate(
        [{ inset: inset.map((side) => `${side}px`).join(" ") }, { inset: "0px" }],
        TIMING,
      ),
      action.current.animate(
        [
          {
            transform: `translate(${from.action.right - button.right}px, ${from.action.top - button.top}px)`,
          },
          { transform: "none" },
        ],
        TIMING,
      ),
      rest.current.animate(
        [{ transform: `translateY(${from.rest.top - below.top}px)` }, { transform: "none" }],
        TIMING,
      ),
    ];
  }, [active]);

  return { box, action, rest, capture };
}

export function useSlidingMark(active: string) {
  const list = useRef<HTMLDivElement>(null);
  const pill = useRef<HTMLSpanElement>(null);

  useBrowserLayoutEffect(() => {
    const node = list.current;
    if (!node) return;
    function place() {
      const selected = node?.querySelector<HTMLElement>('[aria-selected="true"]');
      if (!node || !selected || !pill.current) return;
      pill.current.style.transform = `translate(${selected.offsetLeft}px, ${selected.offsetTop}px)`;
      node.dataset["placed"] = "";
    }
    place();
    const observer = new ResizeObserver(place);
    observer.observe(node);
    return () => observer.disconnect();
  }, [active]);

  return { list, pill };
}

export function useInView(ref: RefObject<HTMLElement | null>) {
  const [live, setLive] = useState(false);

  useEffect(() => {
    const node = ref.current;
    if (!node) return;
    const observer = new IntersectionObserver(([entry]) => setLive(Boolean(entry?.isIntersecting)));
    observer.observe(node);
    return () => observer.disconnect();
  }, [ref]);

  return live;
}

import { useEffect, useRef, useState } from "react";

const CORNERS = [
  "M5 22V11a6 6 0 0 1 6-6h11",
  "M74 5h11a6 6 0 0 1 6 6v11",
  "M91 74v11a6 6 0 0 1-6 6H74",
  "M22 91H11a6 6 0 0 1-6-6V74",
];

export function Mascot() {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [live, setLive] = useState(false);

  useEffect(() => {
    const node = canvas.current;
    if (!node) return;
    const controller = new AbortController();
    const nearby = new IntersectionObserver(
      ([entry]) => {
        if (!entry?.isIntersecting) return;
        nearby.disconnect();
        void import("@/kiekje/mascot").then(({ startMascot }) => {
          if (!controller.signal.aborted) setLive(startMascot(node, controller.signal));
        });
      },
      { rootMargin: "600px 0px" },
    );
    nearby.observe(node);
    return () => {
      nearby.disconnect();
      controller.abort();
    };
  }, []);

  return (
    <span className="kk-mascot" data-live={live}>
      <img src="/mascot.webp" width="256" height="256" alt="" />
      <canvas ref={canvas} aria-hidden="true" />
      <svg viewBox="0 0 96 96" aria-hidden="true">
        {CORNERS.map((corner) => (
          <path key={corner} d={corner} />
        ))}
      </svg>
    </span>
  );
}

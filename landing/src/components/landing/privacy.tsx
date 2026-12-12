import { useEffect, useRef, useState } from "react";

import { LINKS, PRIVACY, type PrivacyArt } from "@/kiekje/content";

import { Icon } from "./icons";

type Place = { id: string; name: string; detail: string; x: number; y: number };
type Scene = {
  kind: "wide" | "tall";
  width: number;
  height: number;
  machine: { x: number; y: number; w: number; h: number };
  app: { x: number; y: number };
  inside: Place[];
  outside: (Place & { gate: { x: number; y: number }; art: PrivacyArt })[];
};

const WIDE: Scene = {
  kind: "wide",
  width: 1120,
  height: 470,
  machine: { x: 1, y: 1, w: 770, h: 468 },
  app: { x: 130, y: 235 },
  inside: [
    { id: "captures", name: "Captures", detail: "~/Pictures/Kiekje", x: 400, y: 80 },
    { id: "recordings", name: "Recordings", detail: "~/Videos/Kiekje", x: 400, y: 180 },
    { id: "index", name: "Gallery index", detail: "~/.local/share/kiekje", x: 400, y: 290 },
    { id: "text", name: "Text extraction", detail: "Tesseract", x: 400, y: 390 },
  ],
  outside: [
    {
      id: "github",
      art: "update",
      name: "Update check, off",
      detail: "api.github.com",
      x: 890,
      y: 130,
      gate: { x: 771, y: 130 },
    },
    {
      id: "litterbox",
      art: "upload",
      name: "Upload, off",
      detail: "litterbox.catbox.moe",
      x: 890,
      y: 340,
      gate: { x: 771, y: 340 },
    },
  ],
};

const TALL: Scene = {
  kind: "tall",
  width: 340,
  height: 590,
  machine: { x: 1, y: 1, w: 338, h: 420 },
  app: { x: 48, y: 60 },
  inside: [
    { id: "captures", name: "Captures", detail: "~/Pictures/Kiekje", x: 110, y: 130 },
    { id: "recordings", name: "Recordings", detail: "~/Videos/Kiekje", x: 110, y: 195 },
    { id: "index", name: "Gallery index", detail: "~/.local/share/kiekje", x: 110, y: 260 },
    { id: "text", name: "Text extraction", detail: "Tesseract", x: 110, y: 325 },
  ],
  outside: [
    {
      id: "github",
      art: "update",
      name: "Update check, off",
      detail: "api.github.com",
      x: 14,
      y: 530,
      gate: { x: 28, y: 421 },
    },
    {
      id: "litterbox",
      art: "upload",
      name: "Upload, off",
      detail: "litterbox.catbox.moe",
      x: 180,
      y: 530,
      gate: { x: 194, y: 421 },
    },
  ],
};

type Entrance = "static" | "waiting" | "drawn";

function insideRoute(scene: Scene, place: Place) {
  const { x, y } = scene.app;
  if (scene.kind === "tall") return `M${x} ${y + 30}V${place.y - 12}q0 12 12 12H${place.x - 14}`;
  const middle = x + 130;
  return `M${x + 40} ${y}C${middle} ${y} ${middle - 10} ${place.y} ${place.x - 14} ${place.y}`;
}

function outsideRoute(scene: Scene, gate: { x: number; y: number }) {
  const { x, y } = scene.app;
  if (scene.kind === "tall") {
    const lane = gate.x < x ? x - 20 : 290;
    if (gate.x < x) return `M${lane} ${y + 30}V${gate.y - 10}`;
    return `M${x + 30} ${y}H${lane - 12}q12 0 12 12V372q0 12 -12 12H${gate.x + 12}q-12 0 -12 12V${gate.y - 10}`;
  }
  return `M${x + 40} ${y}C${x + 120} ${y} ${x + 110} ${gate.y} ${x + 230} ${gate.y}H${gate.x - 12}`;
}

function beyondRoute(scene: Scene, place: Scene["outside"][number]) {
  const { gate } = place;
  return scene.kind === "tall"
    ? `M${gate.x} ${gate.y + 12}V${place.y - 24}`
    : `M${gate.x + 12} ${gate.y}H${place.x - 14}`;
}

function Drawing({ scene, focus }: { scene: Scene; focus: PrivacyArt | null }) {
  const { machine, app } = scene;
  return (
    <svg
      className="kk-map-scene"
      data-kind={scene.kind}
      data-focus={focus ?? "none"}
      viewBox={`0 0 ${scene.width} ${scene.height}`}
      aria-hidden="true"
    >
      <rect
        className="kk-map-machine"
        x={machine.x}
        y={machine.y}
        width={machine.w}
        height={machine.h}
        rx="16"
      />
      <text className="kk-map-place" x={scene.kind === "wide" ? 28 : 100} y={40}>
        Your machine
      </text>
      {scene.outside.map((place, index) => (
        <g key={place.id} className="kk-map-out" data-art={place.art} data-order={index}>
          <path className="kk-map-route" d={outsideRoute(scene, place.gate)} pathLength={100} />
          <path className="kk-map-reach" d={outsideRoute(scene, place.gate)} pathLength={100} />
          <path className="kk-map-beyond" d={beyondRoute(scene, place)} />
          <rect
            className="kk-map-gate"
            x={place.gate.x - (scene.kind === "wide" ? 3 : 14)}
            y={place.gate.y - (scene.kind === "wide" ? 14 : 3)}
            width={scene.kind === "wide" ? 6 : 28}
            height={scene.kind === "wide" ? 28 : 6}
            rx="3"
          />
          <text className="kk-map-name" x={place.x} y={place.y - 4}>
            {place.name}
          </text>
          <text className="kk-map-detail" x={place.x} y={place.y + 16}>
            {place.detail}
          </text>
        </g>
      ))}
      {scene.inside.map((place, index) => (
        <g key={place.id} className="kk-map-in" data-place={place.id} data-order={index}>
          <path className="kk-map-route" d={insideRoute(scene, place)} pathLength={100} />
          {place.id === "text" && (
            <path className="kk-map-reach" d={insideRoute(scene, place)} pathLength={100} />
          )}
          <path
            className="kk-map-packet"
            d={insideRoute(scene, place)}
            pathLength={100}
            style={{ animationDelay: `${index * -1100}ms` }}
          />
          <circle className="kk-map-node" cx={place.x} cy={place.y} r="4" />
          <text className="kk-map-name" x={place.x + 18} y={place.y - 3}>
            {place.name}
          </text>
          <text className="kk-map-detail" x={place.x + 18} y={place.y + 16}>
            {place.detail}
          </text>
        </g>
      ))}
      <image href="/icon.png" x={app.x - 30} y={app.y - 30} width="60" height="60" />
    </svg>
  );
}

export function Privacy() {
  const scene = useRef<HTMLDivElement>(null);
  const [live, setLive] = useState(false);
  const [entrance, setEntrance] = useState<Entrance>("static");
  const [pinned, setPinned] = useState<PrivacyArt | null>(null);
  const [hovered, setHovered] = useState<PrivacyArt | null>(null);
  const focus = hovered ?? pinned;

  useEffect(() => {
    const node = scene.current;
    if (!node) return;
    const observer = new IntersectionObserver(([entry]) => setLive(Boolean(entry?.isIntersecting)));
    observer.observe(node);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    const node = scene.current;
    if (!node || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const { top, bottom } = node.getBoundingClientRect();
    if (top < window.innerHeight && bottom > 0) return;
    setEntrance("waiting");
    const observer = new IntersectionObserver(
      (entries) => {
        if (!entries.some((entry) => entry.isIntersecting)) return;
        observer.disconnect();
        setEntrance("drawn");
      },
      { rootMargin: "-15% 0px -30% 0px" },
    );
    node.querySelectorAll(".kk-map-scene").forEach((drawing) => observer.observe(drawing));
    return () => observer.disconnect();
  }, []);

  return (
    <section id="privacy" className="kk-section" aria-labelledby="privacy-title">
      <div ref={scene} className="kk-container kk-map" data-live={live} data-entrance={entrance}>
        <header>
          <h2 id="privacy-title">Your captures stay on your machine</h2>
          <a className="kk-link" href={LINKS.privacy}>
            Privacy details
            <Icon name="arrow" size={14} />
          </a>
        </header>
        <p className="kk-sr">
          Kiekje saves captures, recordings, the gallery index and extracted text inside your
          machine. The routes to api.github.com and litterbox.catbox.moe stop at its edge, because
          the update check and upload are off.
        </p>
        <Drawing scene={WIDE} focus={focus} />
        <Drawing scene={TALL} focus={focus} />
        <ul className="kk-map-facts" onPointerLeave={() => setHovered(null)}>
          {PRIVACY.map((fact) => (
            <li key={fact.art}>
              <button
                type="button"
                aria-pressed={pinned === fact.art}
                onPointerEnter={(event) => {
                  if (event.pointerType === "mouse") setHovered(fact.art);
                }}
                onFocus={(event) => {
                  if (event.currentTarget.matches(":focus-visible")) setHovered(fact.art);
                }}
                onBlur={() => setHovered(null)}
                onClick={() => setPinned((value) => (value === fact.art ? null : fact.art))}
              >
                <strong>{fact.title}</strong>
                <span>{fact.body}</span>
              </button>
            </li>
          ))}
        </ul>
      </div>
    </section>
  );
}

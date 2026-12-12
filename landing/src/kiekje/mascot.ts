const VERTEX = `
attribute vec2 corner;
void main() {
  gl_Position = vec4(corner, 0.0, 1.0);
}`;

const FRAGMENT = `
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif

uniform vec2 size;
uniform vec2 look;
uniform float lid;
uniform float breath;
uniform float phase;

const float FLOOR = -0.68;
const float VIEW = 1.0;
const float CAMERA = 6.0;
const float BOUND_RADIUS = 0.96;
const vec3 LIGHT = vec3(-0.53, 0.78, 0.33);
const vec3 GLOSS = vec3(-0.52, 0.52, 0.68);
const vec2 FACE = vec2(0.035, 0.13);
const vec2 TILT = vec2(0.946, 0.324);

float smin(float a, float b, float k) {
  float h = max(k - abs(a - b), 0.0) / k;
  return min(a, b) - h * h * k * 0.25;
}

float ball(vec3 p, vec3 center, float radius) {
  return length(p - center) - radius;
}

float ellipsoid(vec3 p, vec3 radii) {
  float k0 = length(p / radii);
  float k1 = length(p / (radii * radii));
  return k0 * (k0 - 1.0) / max(k1, 0.0001);
}

float blob(vec3 p) {
  p.y = FLOOR + (p.y - FLOOR) / (1.0 + 0.045 * breath);
  p.xz /= 1.0 - 0.02 * breath;
  float d = ellipsoid(p - vec3(-0.08, 0.06, 0.0), vec3(0.66, 0.62, 0.54));
  d = smin(d, ball(p, vec3(0.43, -0.24 + 0.015 * sin(phase * 2.0 + 4.0), 0.02), 0.31), 0.13);
  d = smin(d, ball(p, vec3(-0.42 + 0.02 * sin(phase), -0.45, 0.06), 0.24), 0.13);
  d = smin(d, ball(p, vec3(0.04, -0.44, 0.12), 0.21 + 0.012 * sin(phase * 3.0 + 2.0)), 0.13);
  return -smin(-d, p.y - FLOOR, 0.05);
}

vec3 normalAt(vec3 p) {
  const vec2 e = vec2(1.0, -1.0) * 0.004;
  return normalize(
    e.xyy * blob(p + e.xyy) +
    e.yyx * blob(p + e.yyx) +
    e.yxy * blob(p + e.yxy) +
    e.xxx * blob(p + e.xxx)
  );
}

mat3 turn(float yaw, float pitch) {
  float cy = cos(yaw);
  float sy = sin(yaw);
  float cp = cos(pitch);
  float sp = sin(pitch);
  mat3 aroundY = mat3(cy, 0.0, -sy, 0.0, 1.0, 0.0, sy, 0.0, cy);
  mat3 aroundX = mat3(1.0, 0.0, 0.0, 0.0, cp, sp, 0.0, -sp, cp);
  return aroundX * aroundY;
}

void main() {
  vec2 uv = (gl_FragCoord.xy * 2.0 - size) / size.y * VIEW;
  mat3 toWorld = turn(look.x * 0.45, -look.y * 0.24);
  vec3 rayWorld = normalize(vec3(uv, -CAMERA));
  vec3 origin = vec3(0.0, 0.0, CAMERA) * toWorld;
  vec3 ray = rayWorld * toWorld;

  float along = dot(origin, ray);
  float inside = along * along - dot(origin, origin) + BOUND_RADIUS * BOUND_RADIUS;
  if (inside < 0.0) {
    gl_FragColor = vec4(0.0);
    return;
  }
  float reach = sqrt(inside);
  float t = -along - reach;
  float far = -along + reach;

  float nearest = 1000.0;
  float nearestT = t;
  for (int i = 0; i < 48; i++) {
    float d = blob(origin + ray * t);
    if (d < nearest) {
      nearest = d;
      nearestT = t;
    }
    if (d < 0.002 || t > far) break;
    t += d * 0.9;
  }

  float pixel = 2.0 * VIEW / size.y;
  float cover = 1.0 - smoothstep(0.0, pixel * 1.5, nearest - 0.002);
  if (cover < 0.004) {
    gl_FragColor = vec4(0.0);
    return;
  }

  vec3 p = origin + ray * nearestT;
  vec3 n = toWorld * normalAt(p);
  vec3 v = -rayWorld;

  vec3 base = mix(vec3(1.0, 0.26, 0.07), vec3(1.0, 0.5, 0.17), smoothstep(-0.6, -0.05, p.y));
  base = mix(base, vec3(1.0, 0.7, 0.3), smoothstep(-0.05, 0.6, p.y) * (1.0 - 0.5 * smoothstep(0.0, 1.0, n.x)));
  float pink = smoothstep(-0.25, 0.7, n.x) * (0.35 + 0.65 * smoothstep(-0.4, 0.5, n.y));
  base = mix(base, vec3(1.0, 0.43, 0.6), 0.9 * pink);

  vec3 sheen = n - GLOSS;
  float across = dot(sheen.xy, vec2(-0.707, 0.707));
  float streak = dot(sheen.xy, vec2(0.707, 0.707));
  float gloss = exp(-across * across / 0.012 - streak * streak / 0.11);
  float rim = pow(1.0 - max(dot(n, v), 0.0), 3.0);
  vec3 rimColor = mix(vec3(1.0, 0.9, 0.68), vec3(1.0, 0.62, 0.84), smoothstep(-0.2, 0.6, n.x));
  rimColor = mix(vec3(1.0, 0.62, 0.3), rimColor, smoothstep(-0.8, -0.1, n.y));
  vec3 color = base * (0.96 + 0.1 * dot(n, LIGHT));
  color = mix(color, vec3(1.0, 0.97, 0.9), gloss * 0.85);
  color = mix(color, rimColor, rim * 0.8);

  vec2 face = p.xy - FACE - look * vec2(0.034, 0.024);
  face = vec2(dot(face, TILT), dot(face, vec2(-TILT.y, TILT.x)));
  vec2 radii = vec2(0.078, 0.13 * (1.0 - 0.9 * lid));
  vec2 local = vec2((abs(face.x) - 0.172) * sign(face.x), face.y) / radii;
  float edge = pixel / radii.x;
  float pupil = (1.0 - smoothstep(1.0 - edge, 1.0 + edge, length(local))) * step(0.0, p.z);
  float glint = 1.0 - smoothstep(0.5, 1.0, length((local - vec2(-0.56, 0.12)) / vec2(0.17, 0.44)));
  vec3 iris = mix(vec3(0.11, 0.035, 0.03), vec3(1.0, 0.5, 0.16), glint * 0.7 * (1.0 - lid));
  color = mix(color, iris, pupil);

  gl_FragColor = vec4(min(color, 1.0) * cover, cover);
}`;

const BREATH_SECONDS = 3.4;
const WOBBLE_SECONDS = 9;
const BLINK_SECONDS = 0.18;
const POINTER_IDLE_SECONDS = 3;
const STILL_FADE_SECONDS = 0.4;
const MIN_PIXEL_RATIO = 2;
const MAX_PIXEL_RATIO = 3;

type Pose = {
  lookX: number;
  lookY: number;
  lid: number;
  breath: number;
  phase: number;
};

type Box = Pick<DOMRect, "left" | "top" | "width" | "height">;

type Renderer = {
  draw: (pose: Pose) => void;
  fit: () => void;
  dispose: () => void;
};

const REST: Pose = { lookX: 0, lookY: 0, lid: 0, breath: 0, phase: 0 };

function compile(gl: WebGLRenderingContext, kind: number, source: string) {
  const shader = gl.createShader(kind);
  if (!shader) return null;
  gl.shaderSource(shader, source);
  gl.compileShader(shader);
  if (gl.getShaderParameter(shader, gl.COMPILE_STATUS)) return shader;
  gl.deleteShader(shader);
  return null;
}

function link(gl: WebGLRenderingContext) {
  const vertex = compile(gl, gl.VERTEX_SHADER, VERTEX);
  const fragment = compile(gl, gl.FRAGMENT_SHADER, FRAGMENT);
  const program = gl.createProgram();
  if (!vertex || !fragment || !program) return null;
  gl.attachShader(program, vertex);
  gl.attachShader(program, fragment);
  gl.linkProgram(program);
  gl.deleteShader(vertex);
  gl.deleteShader(fragment);
  if (gl.getProgramParameter(program, gl.LINK_STATUS)) return program;
  gl.deleteProgram(program);
  return null;
}

function createRenderer(canvas: HTMLCanvasElement, signal: AbortSignal): Renderer | null {
  const gl = canvas.getContext("webgl", {
    alpha: true,
    antialias: false,
    depth: false,
    stencil: false,
    powerPreference: "low-power",
  });
  if (!gl) return null;
  const context = gl;

  type Bound = {
    program: WebGLProgram;
    buffer: WebGLBuffer | null;
    size: WebGLUniformLocation | null;
    look: WebGLUniformLocation | null;
    lid: WebGLUniformLocation | null;
    breath: WebGLUniformLocation | null;
    phase: WebGLUniformLocation | null;
  };

  function bind(): Bound | null {
    const program = link(context);
    if (!program) return null;
    const buffer = context.createBuffer();
    context.bindBuffer(context.ARRAY_BUFFER, buffer);
    context.bufferData(
      context.ARRAY_BUFFER,
      new Float32Array([-1, -1, 3, -1, -1, 3]),
      context.STATIC_DRAW,
    );
    const corner = context.getAttribLocation(program, "corner");
    context.enableVertexAttribArray(corner);
    context.vertexAttribPointer(corner, 2, context.FLOAT, false, 0, 0);
    context.useProgram(program);
    return {
      program,
      buffer,
      size: context.getUniformLocation(program, "size"),
      look: context.getUniformLocation(program, "look"),
      lid: context.getUniformLocation(program, "lid"),
      breath: context.getUniformLocation(program, "breath"),
      phase: context.getUniformLocation(program, "phase"),
    };
  }

  let bound = bind();
  if (!bound) return null;
  let last = REST;

  function fit() {
    const ratio = Math.min(
      Math.max(window.devicePixelRatio || 1, MIN_PIXEL_RATIO),
      MAX_PIXEL_RATIO,
    );
    const side = Math.max(1, Math.round(canvas.clientWidth * ratio));
    if (canvas.width !== side || canvas.height !== side) {
      canvas.width = side;
      canvas.height = side;
    }
    context.viewport(0, 0, side, side);
  }

  function draw(pose: Pose) {
    last = pose;
    if (!bound) return;
    context.uniform2f(bound.size, canvas.width, canvas.height);
    context.uniform2f(bound.look, pose.lookX, pose.lookY);
    context.uniform1f(bound.lid, pose.lid);
    context.uniform1f(bound.breath, pose.breath);
    context.uniform1f(bound.phase, pose.phase);
    context.drawArrays(context.TRIANGLES, 0, 3);
  }

  function onLost(event: Event) {
    event.preventDefault();
    bound = null;
  }

  function onRestored() {
    bound = bind();
    fit();
    draw(last);
  }

  canvas.addEventListener("webglcontextlost", onLost, { signal });
  canvas.addEventListener("webglcontextrestored", onRestored, { signal });
  fit();

  return {
    draw,
    fit,
    dispose: () => {
      if (!bound) return;
      context.deleteBuffer(bound.buffer);
      context.deleteProgram(bound.program);
    },
  };
}

/**
 * @name gazeToward
 * @description Turns a pointer position into the mascot's look direction: proportional
 * within three box widths of its centre, a unit vector beyond that. Y points up.
 *
 * @example
 * const [lookX, lookY] = gazeToward(event.clientX, event.clientY, canvas.getBoundingClientRect());
 */
export function gazeToward(pointerX: number, pointerY: number, box: Box): [number, number] {
  const x = pointerX - (box.left + box.width / 2);
  const y = box.top + box.height / 2 - pointerY;
  const scale = 1 / Math.max(Math.hypot(x, y), box.width * 3, 1);
  return [x * scale, y * scale];
}

/**
 * @name startMascot
 * @description Renders the Kiekje blob in 3D on a WebGL canvas: it breathes, blinks and
 * looks at the pointer. Frames are drawn only while the canvas is on screen and the tab is
 * visible, and reduced motion gets one still frame. It stops when the signal aborts.
 * Returns false when WebGL is unavailable.
 *
 * @example
 * const controller = new AbortController();
 * if (!startMascot(canvas, controller.signal)) showFallbackIcon();
 */
export function startMascot(canvas: HTMLCanvasElement, signal: AbortSignal): boolean {
  const renderer = createRenderer(canvas, signal);
  if (!renderer) return false;
  const view = renderer;

  const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  let frame = 0;
  let previous = 0;
  let clock = 0;
  let onScreen = false;
  let lookX = 0;
  let lookY = 0;
  let wanderX = 0;
  let wanderY = 0;
  let nextGlance = 1.2;
  let blinkEnd = 0;
  let nextBlink = 1.6;
  let pointerX = 0;
  let pointerY = 0;
  let pointerAt = -Infinity;

  function target(): [number, number] {
    if (clock < STILL_FADE_SECONDS) return [0, 0];
    if (clock - pointerAt < POINTER_IDLE_SECONDS) {
      return gazeToward(pointerX, pointerY, canvas.getBoundingClientRect());
    }
    if (clock >= nextGlance) {
      const centre = Math.random() < 0.4;
      wanderX = centre ? 0 : Math.random() * 2 - 1;
      wanderY = centre ? 0 : Math.random() * 0.8 - 0.4;
      nextGlance = clock + 1.4 + Math.random() * 2.2;
    }
    return [wanderX, wanderY];
  }

  function tick(now: number) {
    const delta = previous ? Math.min(0.05, (now - previous) / 1000) : 0;
    previous = now;
    clock += delta;

    const [goalX, goalY] = target();
    const ease = 1 - Math.exp(-delta * 7);
    lookX += (goalX - lookX) * ease;
    lookY += (goalY - lookY) * ease;

    if (clock >= nextBlink) {
      blinkEnd = clock + BLINK_SECONDS;
      nextBlink = clock + 2.2 + Math.random() * 3.6;
    }
    const lid = clock < blinkEnd ? Math.sin((Math.PI * (blinkEnd - clock)) / BLINK_SECONDS) : 0;

    view.draw({
      lookX,
      lookY,
      lid,
      breath: Math.sin((clock / BREATH_SECONDS) * Math.PI * 2),
      phase: ((clock / WOBBLE_SECONDS) % 1) * Math.PI * 2,
    });
    frame = requestAnimationFrame(tick);
  }

  function sync() {
    cancelAnimationFrame(frame);
    frame = 0;
    previous = 0;
    if (!onScreen || document.hidden) return;
    if (reduced) {
      view.draw(REST);
      return;
    }
    frame = requestAnimationFrame(tick);
  }

  function onPointer(event: PointerEvent) {
    pointerX = event.clientX;
    pointerY = event.clientY;
    pointerAt = clock;
  }

  function onResize() {
    view.fit();
    if (!frame) view.draw(REST);
  }

  const watcher = new IntersectionObserver(([entry]) => {
    onScreen = Boolean(entry?.isIntersecting);
    sync();
  });
  const sizer = new ResizeObserver(onResize);

  function stop() {
    cancelAnimationFrame(frame);
    watcher.disconnect();
    sizer.disconnect();
    view.dispose();
  }

  watcher.observe(canvas);
  sizer.observe(canvas);
  document.addEventListener("visibilitychange", sync, { signal });
  window.addEventListener("resize", onResize, { signal });
  if (!reduced) window.addEventListener("pointermove", onPointer, { passive: true, signal });
  signal.addEventListener("abort", stop, { once: true });
  view.draw(REST);
  return true;
}

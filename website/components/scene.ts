import * as T from "three";
import { gsap } from "gsap";
import { ScrollTrigger } from "gsap/ScrollTrigger";
import { shapes } from "./Avatar";
import { attachPull, portraitWidth, reaction, type Shape } from "./reactions";

const styles = {
  hexagon: { tint: 0xff8a08, roll: .25, yaw: .34, pitch: .12 },
  cat: { tint: 0x9c6aff, roll: -.27, yaw: -.38, pitch: .15 },
  flower: { tint: 0x9adf32, roll: -.32, yaw: .22, pitch: -.25 },
  ghost: { tint: 0xff6079, roll: .27, yaw: -.28, pitch: -.24 },
};


// Inflate the same cubic outlines as the desktop and phone apps. Rings round off
// towards the face, so even the pointed ears have a smooth, domed front.
function bodyGeometry(shape: Shape) {
  const { curves } = shapes.find(({slug}) => slug === shape)!;
  const path = new T.Path();
  const last = curves.at(-1)!;
  path.moveTo(last[4], last[5]);
  for (const [a, b, c, d, x, y] of curves) path.bezierCurveTo(a, b, c, d, x, y);

  const segments = 108, rings = 40;
  const outline = path.getSpacedPoints(segments).slice(0, segments);
  const positions: number[] = [];
  const indices: number[] = [];
  for (let row = 0; row <= rings; row++) {
    const angle = Math.PI * (row / rings - .5);
    const radius = Math.pow(Math.cos(angle), .78);
    const z = Math.sign(angle) * Math.pow(Math.abs(Math.sin(angle)), .78) * 18;
    // Soften the folds towards the pole of each hemisphere.
    const blur = .25 + 7 * (1 - radius);
    outline.forEach((point, i) => {
      const smoothed = point.clone();
      let sum = 1;
      for (let d = 1; d <= 3 * blur; d++) {
        const weight = Math.exp(-.5 * (d / blur) ** 2);
        smoothed.addScaledVector(outline[(i + d) % segments], weight);
        smoothed.addScaledVector(outline[(i + segments - d) % segments], weight);
        sum += 2 * weight;
      }
      const {x, y} = smoothed.divideScalar(sum);
      positions.push((x - 32) * radius, (32 - y) * radius, z);
      if (row === 0) return;
      const a = row * segments + i;
      const b = row * segments + (i + 1) % segments;
      indices.push(a, b, a - segments, b, b - segments, a - segments);
    });
  }
  const geo = new T.BufferGeometry();
  geo.setAttribute("position", new T.Float32BufferAttribute(positions, 3));
  geo.setIndex(indices);
  geo.computeVertexNormals();
  return geo;
}

const vertexShader = `
  varying vec3 vNormal, vPoint;
  void main() {
    vPoint = position;
    vNormal = normalMatrix * normal;
    gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.);
  }`;

const fragmentShader = `
  varying vec3 vNormal, vPoint;
  uniform vec3 tint;
  uniform float faceY;
  uniform vec2 blink;
  uniform bool eye;
  void main() {
    vec3 n = normalize(vNormal);
    vec3 light = normalize(vec3(-.5, .82, .64));
    float diffuse = dot(n, light);
    float rim = pow(1. - max(0., n.z), 3.);
    vec3 sheen = normalize(vec3(-.53, .84, 1.));
    float softbox = max(0., dot(n, sheen));
    float back = max(0., dot(n, normalize(vec3(.71,.81,.21))));
    float noise = fract(52.982 * fract(dot(gl_FragCoord.xy, vec2(.06711,.005837)))) - .5;
    vec3 color;
    if (eye) {
      color = vec3(.005, .004, .009) + .038 * pow(softbox, 8.) + .3 * pow(softbox, 76.) + .05 * rim;
    } else {
      vec3 shadow = tint * vec3(.67, .39, .50);
      color = mix(shadow, tint * 1.06, smoothstep(-.65,.7,diffuse));
      color += tint * vec3(.15, .09, .12) * max(0., -n.y);
      color += vec3(.32,.33,.31) * pow(softbox, 11.) + .25 * pow(softbox, 55.);
      color += vec3(.29,.32,.5) * pow(back, 6.) + vec3(.29,.35,.42) * rim;
      vec2 p = abs(vPoint.xy - vec2(.6, faceY - .86));
      float dist = length(vec2(p.x - 6.35, max(0., p.y - 3.8 * (vPoint.x < 0. ? blink.x : blink.y))));
      color *= 1. - .47 * (1. - smoothstep(2., 6., dist)) * step(0., vPoint.z);
      color += .023 * noise * (.3 + color);
    }
    gl_FragColor = vec4(color, 1.);
    #include <colorspace_fragment>
  }`;

function makeBot(slot: HTMLElement, layer: HTMLElement, signal: AbortSignal) {
  const shape = slot.dataset.shape as Shape;
  const guide = document.querySelector<HTMLButtonElement>(`[data-guide="${shape}"]`)!;
  const canvas = document.createElement("canvas");
  const context = canvas.getContext("webgl2", { alpha: true, antialias: true });
  if (!context) return;
  const renderer = new T.WebGLRenderer({ canvas, context });
  const scene = new T.Scene();
  const surface = document.createElement("div");
  surface.className = "portrait";
  surface.style.width = portraitWidth + "px";
  surface.append(canvas);
  layer.append(surface);
  const style = styles[shape];
  const faceY = 32 - shapes.find(s => s.slug === shape)!.face[1];
  const blink = new T.Vector2(1, 1);
  const makeMaterial = (eye: boolean) => new T.ShaderMaterial({
    vertexShader, fragmentShader,
    uniforms: { tint: {value: new T.Color(style.tint)}, eye: {value: eye}, faceY: {value: faceY}, blink: {value: blink} },
  });
  const body = new T.Mesh(bodyGeometry(shape), makeMaterial(false));
  const lens = new T.CapsuleGeometry(3.35, 7.6, 6, 20);
  const glass = makeMaterial(true);
  const eyes = [-1, 1].map(sign => {
    const eye = new T.Mesh(lens, glass);
    eye.position.set(sign * 6.35, faceY, 17.45);
    eye.rotation.y = sign * .12;
    eye.scale.z = .6;
    body.add(eye);
    return eye;
  });
  scene.add(body);
  const gesture = reaction(surface, shape, "#" + style.tint.toString(16));
  const dispose = () => {
    gesture.dispose();
    surface.remove();
    body.geometry.dispose();
    body.material.dispose();
    lens.dispose();
    glass.dispose();
    renderer.dispose();
    renderer.forceContextLoss();
  };
  return { slot, shape, link: slot.querySelector("a")!, guide, surface, renderer, scene, dispose,
    body, eyes, blink, style, pose: gesture.pose, play: gesture.play, pull: attachPull(guide, signal),
    gaze: new T.Vector2(), enter: 0, arriving: false,
    from: new T.Vector3(), to: new T.Vector3() };
}

const { smoothstep, lerp } = T.MathUtils;
type Bot = NonNullable<ReturnType<typeof makeBot>>;

function anchor(node: HTMLElement, out: T.Vector3, scroll: number) {
  const box = node.getBoundingClientRect();
  out.set(box.left + box.width / 2, box.top + box.height / 2 + scroll, box.width);
}

// Keep the canvas in the document with the content it belongs to. Once landed,
// the compositor scrolls both together, even between two WebGL frames.
function flight(bot: Bot, scroll: number, gutter: number, width: number, height: number) {
  const { from, to, shape } = bot;
  const desktop = width > 980;
  const side = from.x < width / 2 ? 1 : -1;
  const lane = side === 1 ? gutter / 2 : width - gutter / 2;
  const low = shape === "flower" || shape === "ghost";
  const laneY = Math.min(height, 960) * (low ? .62 : .22);
  const laneSize = Math.min(115, gutter * .8, height * .18);
  const leaving = smoothstep(scroll, 0, from.y * .89);
  const arc = Math.sin(leaving * Math.PI);
  const exitStart = shape === "ghost" ? 280 : shape === "hexagon" ? 395 : 500;
  const exit = smoothstep(scroll, exitStart, exitStart + 290);
  const dock = lane - side * exit * (gutter + 75);
  const across = smoothstep(scroll, 0, Math.min(190, from.y * .68));
  let x = from.x, y = from.y, size = from.z, roll = 0, yaw = 0, squash = 0;
  if (desktop) {
    x = lerp(from.x, dock, across);
    y = lerp(from.y, scroll + laneY, low ? leaving : leaving * leaving) - arc * (low ? 8 : 42);
    size = lerp(from.z, laneSize, leaving);
    roll = side * (arc * .64 - exit * .9);
    yaw = side * (leaving * .47 - arc * .74);
    if (shape === "cat") {
      // Nova stays in the margin until she clears the bottom of the demo.
      x = lerp(from.x, lane, across);
      roll = side * arc * .64;
    } else {
      y += Math.sin(exit * Math.PI) * (low ? 85 : -82);
    }
  }

  const travel = Math.min(610, height * .62);
  const end = to.y - Math.min(645, height * .5);
  const progress = T.MathUtils.clamp((scroll - end + travel) / travel, 0, 1);
  if (progress > 0) {
    const p = smoothstep(progress, 0, .84);
    const turn = Math.sin(Math.PI * p);
    const bounce = Math.sin(Math.PI * smoothstep(progress, .74, 1));
    const distance = Math.min(to.z, width * .28);
    // Each entrance is reversible. No delayed tween has to catch up on a fling.
    size = to.z * (1 - .5 * (1 - p));
    yaw = turn * side * .52;
    roll = side * turn * .65;
    squash = bounce * .09;
    if (shape === "cat" && desktop) {
      const curve = smoothstep(progress, .32, .86);
      x = lerp(lane, to.x, curve);
      y = lerp(y, to.y, smoothstep(progress, 0, .53)) - turn * 48 + bounce * 12;
      size = lerp(laneSize, to.z, curve);
      yaw = lerp(side * .47, 0, p) - turn * .14;
    } else {
      x = to.x - side * (1 - p) * (desktop ? to.x + to.z : distance * .38);
      y = to.y - turn * distance * .34 + bounce * 12;
      if (shape === "flower") {
        // Grow inside the middle tile, leaving the app links clear.
        x = to.x - side * (1 - p) * distance * .25;
        roll = (1 - p) * .87;
      } else if (shape === "ghost") {
        x = to.x + distance * .32 * Math.sin(p * 2 * Math.PI);
        y = to.y + distance * (1 - p) * 1.22 - turn * distance * .26;
        roll = turn * .58;
      } else if (shape === "hexagon") {
        x = to.x + (1 - p) * distance * 1.38;
        y = to.y + (1 - p) * distance * 1.5 - turn * distance * .62 + bounce * 12;
      }
    }
  }
  return { x, y, size, roll, yaw, squash };
}

// A small, independently composited portrait per character avoids clearing and
// resolving a full-screen, multisampled Retina buffer on every animation frame.
const padding = 1.32;
const half = 74 * padding / 2;

export function animate(host: HTMLDivElement) {
  const main = host.closest("main")!;
  const app = main.querySelector<HTMLElement>(".window")!;
  const layer = document.createElement("div");
  layer.className = "crew-scene";
  layer.setAttribute("aria-hidden", "true");
  const listeners = new AbortController();
  const { signal } = listeners;
  const bots: Bot[] = [];
  for (const slot of host.querySelectorAll<HTMLElement>("[data-shape]")) {
    const bot = makeBot(slot, layer, signal);
    if (!bot) {
      listeners.abort();
      bots.forEach(b => b.dispose());
      return;
    }
    bots.push(bot);
  }
  main.append(layer);
  const camera = new T.OrthographicCamera(-half, half, half, -half, .1, 200);
  camera.position.z = 100;
  const pointer = new T.Vector2();
  let tracking = false;
  window.addEventListener("pointermove", e => {
    tracking = e.pointerType === "mouse";
    pointer.set(e.clientX, e.clientY);
  }, {signal});
  document.addEventListener("pointerleave", () => { tracking = false; }, {signal});

  const intro = gsap.timeline({ paused: true });
  const skipIntro = window.scrollY > 80 || (location.hash && location.hash !== "#top");
  bots.forEach((bot, i) => {
    const at = .2 + i * .32;
    intro.fromTo([bot.surface, bot.link], { opacity: 0 },
      { opacity: 1, duration: .94, ease: "sine.inOut", clearProps: "opacity" }, at)
      .to(bot, { enter: 1, duration: 1.36, ease: "power2.out" }, at);
    const targets: HTMLElement[] = [bot.link, bot.guide];
    for (const el of targets) {
      el.addEventListener("pointerenter", e => { if (e.pointerType === "mouse") bot.play(); }, {signal});
      el.addEventListener("focus", () => bot.play(), {signal});
    }
    bot.link.addEventListener("click", e => {
      if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
      bot.arriving = true;
      bot.play();
    }, {signal});
    bot.guide.closest("section")!.addEventListener("click", e => {
      if ((e.target as Element).closest("button, summary")) bot.play(true);
    }, {signal});
    bot.renderer.domElement.addEventListener("webglcontextlost", dispose, {signal});
  });

  if (skipIntro) intro.progress(1);

  let width = 0, height = 0, gutter = 0, frame = 0, last = 0;
  let moved = true;
  function refresh() {
    width = document.documentElement.clientWidth;
    height = window.innerHeight;
    gutter = (width - app.offsetWidth) / 2;
    const scroll = window.scrollY;
    for (const bot of bots) {
      anchor(bot.slot, bot.from, scroll);
      anchor(bot.guide, bot.to, scroll);
    }
    const ratio = Math.min(window.devicePixelRatio, 1.8);
    for (const bot of bots) {
      const size = Math.ceil(Math.max(bot.from.z, bot.to.z) * padding * ratio);
      if (size !== bot.renderer.domElement.width) bot.renderer.setSize(size, size, false);
    }
    updatePaths();
  }
  const resize = new ResizeObserver(refresh);
  resize.observe(main);
  resize.observe(host);
  for (const {guide} of bots) resize.observe(guide);
  window.addEventListener("resize", refresh, {signal});
  ScrollTrigger.addEventListener("refresh", refresh);
  window.addEventListener("scroll", updatePaths, {signal, passive: true});
  function updatePaths() {
    moved = true;
    wake();
  }
  function wake() {
    if (!signal.aborted && !frame) frame = requestAnimationFrame(paint);
  }
  const paths: ReturnType<typeof flight>[] = [];
  function paint(now: number) {
    frame = 0;
    const scroll = window.scrollY;
    const follow = 1 - Math.exp(-Math.min((now - last) * .009, 1));
    last = now;
    let visible = false;
    bots.forEach((bot, i) => {
      const {body, eyes, style, gaze, enter, pose, surface, pull} = bot;
      if (moved) {
        const path = paths[i] = flight(bot, scroll, gutter, width, height);
        const {x, y, size} = path;
        const radius = size * .82;
        const hidden = y <= scroll - radius || y >= scroll + height + radius ||
          x <= -radius || x >= width + radius || size <= 1;
        if (surface.hidden !== hidden) surface.hidden = hidden;
        if (!hidden) {
          const center = portraitWidth / 2;
          surface.style.transform = `translate3d(${x-center}px,${y-center}px,0) scale(${size * padding / portraitWidth})`;
          // Keep the native anchor navigation. Save the main gesture for the
          // destination so it doesn't play while the character is off screen.
          if (bot.arriving && bot.to.y - scroll < height * .68) {
            bot.arriving = false;
            bot.play(true);
          }
        }
        const clickable = scroll < 780 && !hidden && y < bot.to.y - bot.to.z;
        if (clickable) {
          bot.link.style.transform = `translate3d(${x-bot.from.x}px,${y-bot.from.y}px,0) scale(${size / bot.from.z})`;
        }
        bot.link.style.visibility = clickable ? "" : "hidden";
      }
      if (surface.hidden) return;
      visible = true;
      const {x, y, size, roll, yaw, squash} = paths[i];
      if (pull.x || pull.y) surface.style.translate = `${pull.x * size}px ${pull.y * size}px`;
      else if (surface.style.translate) surface.style.translate = "";
      const t = now * .001 + i * 1.8;
      const stretch = pose.stretch - squash + Math.abs(pull.y) * .63 - Math.abs(pull.x) * .24;
      const scale = .83 + .17 * enter;
      body.scale.set(scale / Math.sqrt(stretch), scale * stretch, scale);
      body.position.y = 2.45 * Math.sin(t * 1.24) - 9 * (1 - enter);
      const goalX = tracking ? Math.tanh((pointer.x - x) / 280) : Math.sin(t * .93) * .27;
      const goalY = tracking ? Math.tanh((pointer.y - (y - scroll)) / 300) : Math.cos(t * .71) * .22;
      gaze.x = lerp(gaze.x, goalX, follow);
      gaze.y = lerp(gaze.y, goalY, follow);
      const facing = tracking ? .35 : 1;
      body.rotation.set(style.pitch * facing + gaze.y * .38 + pose.pitch,
        style.yaw * facing + gaze.x * .46 + yaw + pose.yaw,
        style.roll + .076 * Math.cos(t * 1.14) + roll + pose.roll - pull.x * .95
        + (1 - enter) * (i % 2 ? -1 : 1) * .28, "ZXY");
      const phase = ((t + .2) % (4.4 + i * .65)) - 2;
      const closing = 1 - smoothstep(Math.abs(phase), .014, .11);
      bot.blink.x = eyes[0].scale.y = 1 - .86 * Math.max(closing, pose.wink);
      bot.blink.y = eyes[1].scale.y = 1 - .86 * closing;
      bot.renderer.render(bot.scene, camera);
    });
    if (!lastPainted) {
      document.documentElement.classList.add("live");
      if (!skipIntro) intro.play();
      lastPainted = true;
    }
    moved = false;
    if (visible) wake();
  }
  let lastPainted = false;
  function dispose() {
    if (signal.aborted) return;
    listeners.abort();
    cancelAnimationFrame(frame);
    resize.disconnect();
    ScrollTrigger.removeEventListener("refresh", refresh);
    intro.kill();
    document.documentElement.classList.remove("live");
    layer.remove();
    for (const bot of bots) {
      bot.link.removeAttribute("style");
      bot.dispose();
    }
  }
  refresh();
  return dispose;
}

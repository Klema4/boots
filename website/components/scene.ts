import * as T from "three";
import { gsap } from "gsap";
import { ScrollTrigger } from "gsap/ScrollTrigger";
import { shapes } from "./Avatar";

const styles = {
  hexagon: { tint: 0xff8a08, roll: .25, yaw: .34, pitch: .12 },
  cat: { tint: 0x9c6aff, roll: -.27, yaw: -.38, pitch: .15 },
  flower: { tint: 0x9adf32, roll: -.32, yaw: .22, pitch: -.25 },
  ghost: { tint: 0xff6079, roll: .27, yaw: -.28, pitch: -.24 },
};

type Shape = keyof typeof styles;

// Inflate the same cubic outlines as the desktop and phone apps. Rings round off
// towards the face, so even the pointed ears have a smooth, domed front.
function bodyGeometry(shape: Shape) {
  const { curves } = shapes.find(({slug}) => slug === shape)!;
  const path = new T.Path();
  const last = curves.at(-1)!;
  path.moveTo(last[4], last[5]);
  for (const [a, b, c, d, x, y] of curves) path.bezierCurveTo(a, b, c, d, x, y);

  const segments = 120, rings = 48;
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
  uniform float faceY, blink;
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
      float dist = length(vec2(p.x - 6.35, max(0., p.y - 3.8 * blink)));
      color *= 1. - .47 * (1. - smoothstep(2., 6., dist)) * step(0., vPoint.z);
      color += .023 * noise * (.3 + color);
    }
    gl_FragColor = vec4(color, 1.);
    #include <colorspace_fragment>
  }`;

function makeBot(slot: HTMLElement) {
  const shape = slot.dataset.shape as Shape;
  const style = styles[shape];
  const faceY = 32 - shapes.find(s => s.slug === shape)!.face[1];
  const blink = { value: 1 };
  const makeMaterial = (eye: boolean) => new T.ShaderMaterial({
    vertexShader, fragmentShader,
    uniforms: { tint: {value: new T.Color(style.tint)}, eye: {value: eye}, faceY: {value: faceY}, blink },
  });
  const body = new T.Mesh(bodyGeometry(shape), makeMaterial(false));
  const eyes = new T.Group();
  const lens = new T.CapsuleGeometry(3.35, 7.6, 8, 24);
  const glass = makeMaterial(true);
  for (const sign of [-1, 1]) {
    const eye = new T.Mesh(lens, glass);
    eye.position.set(sign * 6.35, 0, 17.45);
    eye.rotation.y = sign * .12;
    eye.scale.z = .6;
    eyes.add(eye);
  }
  eyes.position.y = faceY;
  body.add(eyes);
  const guide = document.querySelector<HTMLElement>(`[data-guide="${shape}"]`)!;
  return { slot, link: slot.querySelector("a")!, guide, body, eyes, blink, style, gaze: new T.Vector2(),
    enter: 0, greet: 0, from: new T.Vector3(), to: new T.Vector3() };
}

// The coordinates stay in document space until the last step. A single WebGL
// canvas can then follow all four paths without moving layout or intercepting taps.
function anchor(node: HTMLElement, out: T.Vector3) {
  const box = node.getBoundingClientRect();
  out.set(box.left + box.width / 2, box.top + box.height / 2 + scrollY, box.width);
}

const { smoothstep, lerp } = T.MathUtils;
type Bot = ReturnType<typeof makeBot>;

function flight(bot: Bot, index: number, gutter: number, width: number, height: number) {
  const { from, to } = bot;
  const side = from.x < width / 2 ? 1 : -1;
  const arrival = smoothstep(to.y - scrollY, Math.min(800, height * .77), Math.min(1150, height + to.z * .5));
  const leaving = smoothstep(scrollY, 0, from.y * .91);
  const dock = side === 1 ? gutter / 2 : width - gutter / 2;
  const lane = index < 2 ? .29 : .65;
  const midY = Math.min(height, 960) * lane;
  const midSize = Math.min(115, gutter * .82, height * .18);

  // The crew slips past the app in its margins. On narrow screens they
  // reappear in the illustration reserved for them, away from the copy.
  let x = from.x, y = from.y - scrollY, size = from.z, roll = 0;
  if (width > 980) {
    const exit = smoothstep(scrollY, from.y * .84, 880 - index * 45);
    const edgeX = dock - side * exit * (gutter + 40);
    // Clear the app corners before descending alongside the chat controls.
    x = lerp(from.x, edgeX, smoothstep(scrollY, 0, Math.min(160, from.y * .72)));
    y = lerp(y, midY, leaving * leaving);
    size = lerp(size, midSize, leaving);
    roll = Math.sin(leaving * Math.PI) * .28 * side;
  }
  if (arrival < 1) {
    const fromEdge = to.x > width / 2 ? width + 90 : -90;
    const distance = width > 980 ? fromEdge - to.x : 20 * side;
    x = to.x + distance * arrival;
    y = to.y - scrollY - Math.sin(Math.PI * arrival) * Math.min(54, to.z * .18);
    size = to.z * (1 - .5 * arrival);
    roll = Math.sin(Math.PI * arrival) * side * .4;
  }
  return { x, y, size, roll };
}

export function animate(host: HTMLDivElement) {
  const canvas = document.createElement("canvas");
  const context = canvas.getContext("webgl2", { alpha: true, antialias: true });
  if (!context) return;
  const renderer = new T.WebGLRenderer({ canvas, context, alpha: true, antialias: true });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio, 1.65));
  canvas.className = "crew-scene";
  canvas.setAttribute("aria-hidden", "true");
  document.body.append(canvas);
  const scene = new T.Scene();
  const camera = new T.OrthographicCamera(0, 1, 1, 0, .1, 2000);
  camera.position.z = 1000;
  const bots = Array.from(host.querySelectorAll<HTMLElement>("[data-shape]"), makeBot);
  const app = document.querySelector<HTMLElement>(".window")!;
  const main = host.closest("main")!;
  const listeners = new AbortController();
  const signal = listeners.signal;
  const pointer = new T.Vector2();
  let tracking = false;
  window.addEventListener("pointermove", e => {
    tracking = e.pointerType === "mouse";
    pointer.set(e.clientX, e.clientY);
  }, {signal});
  document.addEventListener("pointerleave", () => { tracking = false; }, {signal});

  const intro = gsap.timeline();
  bots.forEach((bot, i) => {
    scene.add(bot.body);
    intro.to(bot, {enter: 1, duration: .85, ease: "back.out(1.6)"}, .08 * i);
    const greet = () => {
      gsap.fromTo(bot, {greet: 0}, {greet: 1, duration: .6, ease: "sine.out", overwrite: "auto"});
    };
    bot.link.addEventListener("pointerenter", greet, {signal});
    bot.link.addEventListener("focus", greet, {signal});
    bot.guide.closest("section")!.addEventListener("click", greet, {signal});
  });

  let gutter = 0, frame = 0, last = 0;
  let active = true, moved = true;
  function refresh() {
    const width = document.documentElement.clientWidth, height = window.innerHeight;
    if (camera.right !== width || camera.top !== height) {
      renderer.setSize(width, height, false);
      camera.right = width;
      camera.top = height;
      camera.updateProjectionMatrix();
    }
    gutter = (width - app.offsetWidth) / 2;
    for (const bot of bots) {
      anchor(bot.slot, bot.from);
      anchor(bot.guide, bot.to);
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
    if (active && !frame) frame = requestAnimationFrame(paint);
  }
  function paint(now: number) {
    frame = 0;
    if (now - last < 1000 / 40) return wake();
    last = now;
    let visible = false;
    bots.forEach((bot, i) => {
      const {body, eyes, style, gaze, enter, greet} = bot;
      const {x, y, size, roll} = flight(bot, i, gutter, camera.right, camera.top);
      if (moved) {
        const dx = x - bot.from.x, dy = y + scrollY - bot.from.y;
        bot.link.style.transform = `translate(${dx}px,${dy}px) scale(${size / bot.from.z})`;
        bot.link.style.visibility = scrollY > 825 ? "hidden" : "";
      }
      const radius = size * .6;
      body.visible = y > -radius && y < camera.top + radius && x > -radius && x < camera.right + radius && size > 1;
      if (!body.visible) return;
      visible = true;
      const t = now * .001 + i * 1.8;
      const hop = Math.sin(greet * Math.PI);
      const scale = size / 74 * (.87 + .13 * enter) * (1 + hop * .06);
      body.scale.setScalar(scale);
      body.position.x = x;
      body.position.y = camera.top - y + Math.min(size * .038, 7) * Math.sin(t * 1.25)
        + size * (.08 * hop - .12 * (1 - enter));
      const goalX = tracking ? Math.tanh((pointer.x - x) / 280) : Math.sin(t * .93) * .18;
      const goalY = tracking ? Math.tanh((pointer.y - y) / 300) : Math.cos(t * .71) * .18;
      gaze.x = lerp(gaze.x, goalX, .15);
      gaze.y = lerp(gaze.y, goalY, .15);
      const facing = tracking ? .35 : 1;
      body.rotation.set(style.pitch * facing + gaze.y * .38, style.yaw * facing + gaze.x * .46,
        style.roll + .045 * Math.cos(t * 1.55) + roll + .22 * Math.sin(greet * Math.PI * 2)
        + (1 - enter) * .25, "ZXY");
      const phase = ((t + .2) % (4.4 + i * .65)) - 2;
      const closing = Math.max(1 - smoothstep(Math.abs(phase), .014, .11), hop ** 8);
      bot.blink.value = eyes.scale.y = 1 - .85 * closing;
    });
    moved = false;
    renderer.render(scene, camera);
    document.documentElement.classList.add("live");
    if (visible) wake();
  }
  const fallback = () => {
    active = false;
    cancelAnimationFrame(frame);
    document.documentElement.classList.remove("live");
    bots.forEach(bot => bot.link.removeAttribute("style"));
  };
  canvas.addEventListener("webglcontextlost", fallback, {signal});
  refresh();
  return () => {
    fallback();
    listeners.abort();
    intro.kill();
    gsap.killTweensOf(bots);
    resize.disconnect();
    ScrollTrigger.removeEventListener("refresh", refresh);
    canvas.remove();
    scene.traverse(part => {
      if (part instanceof T.Mesh) {
        part.geometry.dispose();
        part.material.dispose();
      }
    });
    renderer.dispose();
  };
}

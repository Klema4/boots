import { gsap } from "gsap";

export type Shape = "hexagon" | "cat" | "flower" | "ghost";
export const portraitWidth = 300;

// Each accent follows the actual direction of the trick. Draw the leading
// edge first, then chase it with the tail as the character settles.
const strokes = {
  hexagon: ["M33 76 C-6 28 26 -6 55 0 S106 53 73 72", "M11 45 Q3 19 24 6"],
  cat: ["M74 22 C59 4 77 -3 80 10 C91 0 101 17 74 22Z", "M91 33 Q96 30 102 30", "M61 3 L65 -5"],
  flower: ["M4 57 C-2 21 51 -17 85 12", "M96 35 C107 74 38 107 14 77", "M55 92 Q79 90 93 71"],
  ghost: ["M84 71 C120 35 87 5 39 12 S-6 52 19 62", "M77 12 Q61 4 35 7"],
};

function accent(surface: HTMLElement, shape: Shape, color: string) {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 100 100");
  svg.setAttribute("fill", "none");
  svg.setAttribute("stroke-linecap", "round");
  surface.append(svg);
  const draw = gsap.timeline({ paused: true });
  strokes[shape].forEach((d, i) => {
    const path = document.createElementNS(ns, "path");
    path.setAttribute("d", d);
    path.setAttribute("stroke", i ? "#ffb12e" : color);
    path.setAttribute("stroke-width", i ? "1.2" : "1.9");
    path.setAttribute("pathLength", "1");
    // A round cap can paint a dot even when the visible dash has zero length.
    path.setAttribute("visibility", "hidden");
    path.setAttribute("stroke-dasharray", "1 2");
    path.setAttribute("stroke-dashoffset", "1");
    svg.append(path);
    const at = .11 + i * .065;
    draw.set(path, { attr: { visibility: "visible" } }, at)
      .to(path, { attr: { "stroke-dashoffset": 0 }, duration: .32, ease: "power2.out" }, at)
      .to(path, { attr: { "stroke-dashoffset": -1 }, duration: .41, ease: "power2.in" }, at + .39)
      .set(path, { attr: { visibility: "hidden" } });
  });
  return draw;
}

export function reaction(surface: HTMLElement, shape: Shape, color: string) {
  const pose = { pitch: 0, yaw: 0, roll: 0, stretch: 1, wink: 0 };
  const draw = accent(surface, shape, color);
  const sparks = Array.from({ length: 8 }, (_, i) => {
    const spark = document.createElement("i");
    spark.className = i % 2 ? "spark" : "spark glint";
    spark.style.backgroundColor = i % 3 ? color : "#ffbc3b";
    surface.append(spark);
    return spark;
  });
  const canvas = surface.querySelector("canvas")!;
  const tl = gsap.timeline({ paused: true, defaults: { ease: "power2.out" } });
  // Keep the anticipation, movement and landing on separate beats. Travel is in
  // percent of the portrait, so the small and large versions perform the same trick.
  tl.to(pose, { stretch: .82, roll: -.16, duration: .12, ease: "power2.in" })
    .to(canvas, { yPercent: 6, duration: .12, ease: "power2.in" }, 0)
    .addLabel("launch")
    .to(pose, { stretch: 1.13, duration: .13 }, "launch");

  switch (shape) {
    case "hexagon":
      tl.to(canvas, { yPercent: -26, duration: .29 }, "launch")
        .to(pose, { pitch: -Math.PI * 2, roll: .24, duration: .57, ease: "sine.inOut" }, "launch")
        .to(canvas, { yPercent: 5, duration: .28, ease: "power2.in" }, "launch+=.29");
      break;
    case "cat":
      tl.to(canvas, { xPercent: -9, yPercent: -9, scale: 1.15, duration: .25 }, "launch")
        .to(pose, { roll: .66, yaw: .45, pitch: -.15, duration: .3, ease: "back.out(2)" }, "launch")
        .to(pose, { wink: 1, duration: .075, repeat: 1, yoyo: true, repeatDelay: .18 }, "launch+=.12")
        .to(canvas, { xPercent: 0, yPercent: 3, scale: 1, duration: .21, ease: "sine.inOut" }, "launch+=.41");
      break;
    case "flower":
      tl.to(canvas, { yPercent: -12, scale: 1.12, duration: .26 }, "launch")
        .to(pose, { roll: Math.PI * 2, yaw: -.45, duration: .66, ease: "sine.inOut" }, "launch")
        .to(canvas, { yPercent: 4, scale: 1, duration: .26, ease: "power2.in" }, "launch+=.4");
      break;
    case "ghost":
      tl.to(canvas, { xPercent: 14, yPercent: -13, duration: .21 }, "launch")
        .to(pose, { roll: -.62, yaw: .76, duration: .21 }, "launch")
        .to(canvas, { xPercent: -14, yPercent: -19, duration: .35, ease: "sine.inOut" }, "launch+=.21")
        .to(pose, { yaw: -.58, roll: .57, stretch: .95, duration: .35, ease: "sine.inOut" }, "launch+=.21")
        .to(canvas, { xPercent: 0, yPercent: 4, duration: .23, ease: "power2.in" }, "launch+=.56");
  }

  tl.addLabel("land").to(pose, { stretch: .85, duration: .1, ease: "power2.in" }, "land-=.1");
  // Normalize complete turns before the spring takes over.
  if (shape === "flower") tl.set(pose, { roll: 0 }, "land");
  if (shape === "hexagon") tl.set(pose, { pitch: 0 }, "land");
  tl.to(pose, { stretch: 1, yaw: 0, pitch: 0, roll: 0, duration: .58, ease: "back.out(1.2)" }, "land")
    .to(canvas, { yPercent: 0, duration: .44, ease: "back.out(1.3)" }, "land");

  // A small fan of stars follows the gesture, with a different rhythm on each side.
  sparks.forEach((spark, i) => {
    const angle = Math.PI * (i / 4 + .12);
    const radius = portraitWidth * (.43 + i % 3 * .06);
    const at = .18 + i % 3 * .052;
    const x = Math.cos(angle) * radius, y = Math.sin(angle) * radius - (shape === "ghost" ? 0 : portraitWidth * .07);
    // The parent has a fixed local coordinate system, independent of screen size.
    tl.fromTo(spark, { x: x * .42, y: y * .42, scale: 0, rotation: 0 },
      { x, y, scale: 1, rotation: 90, duration: .31, ease: "power3.out" }, at)
      .to(spark, { scale: 0, y: y + portraitWidth * .06, rotation: 160, duration: .33, ease: "power2.in" }, at + .31);
  });
  function play(activate = false) {
    // Clicks often follow a hover by a few frames. Add the flourish without
    // snapping a character back to its starting pose in midair.
    if (!tl.isActive() || (activate && tl.time() > tl.labels.land + .16)) {
      tl.timeScale(activate ? .81 : .73).restart();
    }
    if (activate) draw.timeScale(.79).restart();
  }
  return { pose, play, dispose() { tl.kill(); draw.kill(); } };
}

// Only the large guides can be pulled. The hero characters stay native links.
export function attachPull(guide: HTMLButtonElement, signal: AbortSignal) {
  const pull = { x: 0, y: 0 };
  const settle = gsap.to(pull, { x: 0, y: 0, duration: 1.12, ease: "elastic.out(1,.56)", paused: true });
  let start: { id: number; x: number; y: number; width: number } | undefined;
  guide.disabled = false;
  guide.addEventListener("pointerdown", e => {
    if (!e.isPrimary || e.button !== 0 || start) return;
    guide.setPointerCapture(e.pointerId);
    settle.pause();
    const width = guide.offsetWidth;
    start = { id: e.pointerId, x: e.clientX - pull.x * width, y: e.clientY - pull.y * width, width };
  }, { signal });
  guide.addEventListener("pointermove", e => {
    if (!start || start.id !== e.pointerId) return;
    // Soft limits keep the face inside its illustration, even on a long drag.
    pull.x = .34 * Math.tanh((e.clientX - start.x) / (.34 * start.width));
    pull.y = .17 * Math.tanh((e.clientY - start.y) / (.17 * start.width));
  }, { signal });
  guide.addEventListener("lostpointercapture", e => {
    if (start?.id !== e.pointerId) return;
    start = undefined;
    settle.invalidate().restart();
  }, { signal });
  signal.addEventListener("abort", () => {
    guide.disabled = true;
    settle.kill();
  });
  return pull;
}

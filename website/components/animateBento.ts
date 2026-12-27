import { gsap } from "gsap";
import { reveal } from "./motionTools";

function illustrate(card: HTMLElement, signal: AbortSignal) {
  const find = gsap.utils.selector(card);
  const scene = reveal(card)
    .from(find(".skill-copy > :not(.pick)"), { y: 17, opacity: 0, stagger: .13 })
    .from(find(".pick"), { scale: .58, opacity: 0 }, .3)
    .from(find(".skill-art"), { y: 15, scale: .92, opacity: 0 }, .05);
  // A second, smaller gesture responds to a tap or hover without restarting
  // the entrance or disturbing the position of the button under the pointer.
  const touch = gsap.timeline({ paused: true, defaults: {
    duration: .56, ease: "sine.inOut", yoyo: true, repeat: 1,
  } });
  if (card.querySelector(".memo")) {
    scene.from(find(".memo-page"), { rotation: -12, xPercent: -7, yPercent: 7 }, .12)
      .from(find(".memo-page i"), { scaleX: 0, transformOrigin: "left", stagger: .16, duration: .84 }, .35)
      .from(find(".memo svg"), { scale: .35, rotation: 23, opacity: 0, transformOrigin: "center", ease: "back.out(1.2)" }, .56);
    touch.to(find(".memo svg"), { scale: 1.17, rotation: 8, transformOrigin: "center" });
  } else if (card.querySelector(".datebook")) {
    scene.from(find(".calendar-leaf"), { rotation: 5, yPercent: -13, transformOrigin: "top" }, .12)
      .from(find(".dial"), { xPercent: 22, scale: .75, opacity: 0 }, .32)
      .from(find(".dial i"), { rotation: i => i ? -190 : -155, duration: 1.45, ease: "sine.inOut" }, .38);
    touch.to(find(".dial i:last-child"), { rotation: 360, duration: 1.55, repeat: 0, clearProps: "transform" });
  } else if (card.querySelector(".exchange")) {
    scene.from(find(".exchange > span"), { xPercent: i => i ? 22 : -22, opacity: 0, stagger: .27 }, .1)
      .from(find(".exchange img"), { scale: .55, opacity: 0, stagger: .27 }, .22)
      .from(find(".exchange i"), { scale: 0, duration: .66, stagger: .11 }, .4);
    touch.to(find(".exchange i"), { yPercent: -100, duration: .34, stagger: .12 });
  } else {
    scene.from(find(".mini-sky"), { rotation: -5, scale: .91 }, .08)
      .from(find(".mini-sky i"), { scale: .65, yPercent: 22, opacity: 0 }, .3)
      .from(find(".mini-screen svg"), { xPercent: 60, yPercent: 65, opacity: 0, duration: 1.4 }, .44);
    touch.to(find(".mini-screen svg"), { xPercent: -40, yPercent: -42 })
      .to(find(".mini-sky i"), { scale: .9, duration: .3 }, .43);
  }
  const play = () => {
    if (!touch.isActive() && scene.progress() > .7) touch.restart();
  };
  card.addEventListener("pointerenter", event => { if (event.pointerType === "mouse") play(); }, { signal });
  card.addEventListener("click", play, { signal });
}

function connectors(root: HTMLElement) {
  const grid = root.querySelector<HTMLElement>(".sprout")!;
  const bloom = reveal(grid)
    .from(".app-hub .orbit", { scale: .66, opacity: 0, duration: 1.5, clearProps: "transform" })
    .from(".app-hub .glint", { rotation: -70, scale: 0, stagger: .24 }, .38);

  // Measure distance in tiles so the wave follows both layouts of the mosaic.
  const center = grid.getBoundingClientRect();
  grid.querySelectorAll(".satellite").forEach(link => {
    const { left, top, width } = link.getBoundingClientRect();
    if (!width) return;
    const dx = (left + width / 2 - center.left - center.width / 2) / width;
    const dy = (top + width / 2 - center.top - center.height / 2) / width;
    const delay = Math.hypot(dx, dy) * .14 - .22;
    bloom.from(link, { scale: .84, opacity: 0, x: -dx * 5, y: -dy * 6 }, delay)
      .from(link.querySelector("img"), { scale: .62, opacity: 0, rotation: -Math.sign(dx) * 13,
        duration: 1.26, ease: "back.out(1.06)" }, delay + .18);
  });
}

function hosting(root: HTMLElement) {
  root.querySelectorAll(".night-copy").forEach(copy => {
    reveal(copy).from(copy.children, { y: 20, opacity: 0, stagger: .15 });
  });
  reveal(".devices")
    .from(".phone", { transformPerspective: 1300, rotationY: -16, rotationX: 7, rotation: -6,
      yPercent: 17, scale: .94, duration: 1.7 })
    .from(".status-bar, .phone-name", { opacity: 0, y: 12, stagger: .16 }, .22)
    .from(".phone-name .avatar", { rotation: -22, scale: .58, transformOrigin: "center" }, .34)
    .from(".phone p, .phone small", { x: i => i ? -8 : 8, y: 14, scale: .94, opacity: 0, stagger: .3 }, .45)
    .from(".devices .glint", { scale: 0, rotation: 70, stagger: .25 }, .52)
    .from(".discord", { x: -36, y: 21, rotation: 3, scale: .86, opacity: 0 }, 1.48)
    .from(".discord svg, .discord span", { y: 8, opacity: 0, stagger: .13 }, 1.58);
  reveal(".server-art")
    .from(".server-stack", { y: 20, scale: .9, duration: 1.4 })
    .from(".unit", { yPercent: -44, opacity: 0, stagger: .24, clearProps: "transform" })
    .from(".unit .avatar", { rotation: 35, scale: .35, transformOrigin: "center", opacity: 0 }, .7);
  reveal(".ram-card")
    .from(".ram-card h3, .ram-card p", { opacity: 0, y: 12, stagger: .17 })
    .from(".meter i", { scaleY: .03, duration: 1.32, ease: "sine.inOut", stagger: .032 }, .04);
  reveal(".source-card")
    .from(".source-card > svg:first-child", { rotation: -24, scale: .55, opacity: 0, transformOrigin: "center" })
    .from(".source-card h3, .source-card p", { opacity: 0, y: 14, stagger: .15 }, .1);
}

export function animateBento(root: HTMLElement, signal: AbortSignal) {
  reveal(".nova")
    .from(".nova .orbit", { scale: .7, opacity: 0, duration: 1.62, stagger: .24, clearProps: "transform" })
    .from(".nova .glint", { scale: 0, rotation: 75, stagger: .19 }, .3);
  reveal(".example")
    .from(".example", { opacity: 0, scale: .94, transformOrigin: "50% 0", y: 20 })
    .from(".example span", { y: 8, opacity: 0 }, .14);
  root.querySelectorAll<HTMLElement>(".skill").forEach(card => illustrate(card, signal));
  connectors(root);
  hosting(root);
}

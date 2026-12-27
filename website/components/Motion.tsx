"use client";

import { useRef } from "react";
import { gsap } from "gsap";
import { animateBento } from "./animateBento";
import { animateLineup } from "./lineup";
import { reveal, useMotion } from "./motionTools";

function opening() {
  gsap.timeline({ defaults: { ease: "power2.out", duration: 1.24 } })
    .from("header .wordmark, nav a, .menu-toggle, .github", { opacity: .25, y: -11, stagger: .06 }, 0)
    .from(".headline-line > span", { yPercent: 105, rotation: 4, transformOrigin: "0 100%", stagger: .115 }, 0)
    .from(".hero p", { y: 17, opacity: 0 }, .23)
    .from(".hero-actions .button", { y: 15, scale: .96, opacity: 0, stagger: .13 }, .37)
    .from(".hero-actions svg", { opacity: 0, x: -7, stagger: .14 }, .62)
    .from(".trail", { strokeDashoffset: 96, opacity: 0, duration: 2.45 }, .12)
    .from(".sky .glint", { scale: 0, rotation: -75, stagger: .13, ease: "back.out(1.05)" }, .4);

  // The hero recedes as the demo levels out. Keep its controls in the normal
  // document flow and bind perspective directly to the scroll position.
  gsap.timeline({
    defaults: { ease: "none", duration: 1 },
    scrollTrigger: { trigger: ".opening", start: "top top", endTrigger: ".hero", end: "bottom 15%", scrub: true },
  })
    .to(".hero h1", { yPercent: -32, scale: .95 }, 0)
    .to(".sky .glint", { y: i => -46 - 12 * i }, 0)
    .to(".trail", { yPercent: -25 }, 0)
    .from(".window", { transformPerspective: 1450, transformOrigin: "50% 0%", rotationX: 6,
      scale: .961, y: 10, ease: "power1.out" }, 0);

  // The demo can already be in the first viewport. Its controls and text
  // stay legible even before the first scroll or while restoring a tab.
  gsap.timeline({ defaults: { duration: 1.18, ease: "power2.out" } })
    .from(".lights i", { scale: .8, stagger: .12 }, .12)
    .from(".toolbar .tool, .chat-head > *", { y: 5, stagger: .15 }, .15)
    .from(".pinned button", { y: 6, scale: .95, stagger: .11 }, .24)
    .from(".roster > button", { x: -5, stagger: .12 }, .41);
  reveal(".composer")
    .from(".composer, .mobile-topic", { y: 7, stagger: .16 })
    .from(".composer > span", { rotation: -22, scale: .9 }, .15)
    .from(".hint", { y: 7 }, .24)
    .from(".hint svg", { rotation: -23, transformOrigin: "center" }, .4);
}

function chapters(root: HTMLElement, signal: AbortSignal) {
  root.querySelectorAll(".chapter-copy").forEach(copy => {
    reveal(copy).from(copy.querySelectorAll(":scope > :not(.scout)"), {
      y: 24, stagger: .15, opacity: 0, clearProps: "transform,opacity",
    });
  });
  animateBento(root, signal);
  animateLineup(root.querySelector(".lineup")!, signal);
  reveal(".studio-intro h2")
    .from(".studio-intro > :not(.lineup)", { y: 20, opacity: 0, stagger: .15 })
    .from(".studio-intro .button svg", { x: -10, opacity: 0 }, .48);

  reveal(".scout").from(".scout span", { y: 18, rotation: -32, scale: .45, opacity: 0 }, .3);
  reveal(".questions")
    .from(".questions details", { opacity: 0, y: 20, stagger: .13 })
    .from(".questions summary svg", { scale: .32, transformOrigin: "center", stagger: .13 }, .24);
  root.querySelectorAll("details").forEach(item => {
    const answer = gsap.fromTo(item.querySelector("p"), { y: -7, opacity: .24 },
      { y: 0, opacity: 1, duration: .78, ease: "power2.out", paused: true, immediateRender: false });
    item.addEventListener("toggle", () => { if (item.open) answer.restart(); }, { signal });
  });
  reveal(".start h2").from(".start h2, .start > p", { y: 18, opacity: 0, stagger: .16 });
  reveal(".terminal")
    .from(".terminal", { transformPerspective: 1200, transformOrigin: "50% 100%", rotationX: -6,
      scale: .97, y: 32, duration: 1.4 })
    .from(".steps button", { opacity: 0, y: 11, stagger: .14 }, .1)
    .from(".steps button span", { scale: .4, stagger: .14 }, .25);
}

export function Motion({ children }: { children: React.ReactNode }) {
  const root = useRef<HTMLDivElement>(null);
  useMotion(root, (element, signal) => {
    opening();
    chapters(element, signal);
  });
  return <div ref={root}>{children}</div>;
}

"use client";

import { useRef } from "react";
import { gsap } from "gsap";
import { animateFaq } from "./animateFaq";
import { animateBento } from "./animateBento";
import { animateLineup } from "./lineup";
import { reveal, useMotion } from "./motionTools";

function opening() {
  gsap.timeline({ defaults: { ease: "power2.out", duration: 1.24 } })
    .from("header .wordmark, nav a, .menu-toggle, .header-download", { y: -7, stagger: .045, duration: .6, clearProps: "transform" }, 0)
    .from(".headline-line > span", { yPercent: 105, rotation: 4, transformOrigin: "0 100%", stagger: .115 }, 0)
    .from(".hero p", { y: 17, opacity: 0 }, .23)
    .from(".hero-actions .button", { y: 12, scale: .97, stagger: .08, duration: .76, clearProps: "transform" }, .37)
    .from(".hero-actions svg", { opacity: 0, x: -7, stagger: .14 }, .62)
    .from(".trail", { strokeDashoffset: 96, opacity: 0, duration: 2.45 }, .12)
    .from(".sky .glint", { scale: 0, rotation: -75, stagger: .13, ease: "back.out(1.05)" }, .4);

  // The hero recedes as the demo levels out. Keep its controls in the normal
  // document flow and bind perspective directly to the scroll position.
  gsap.timeline({
    defaults: { ease: "none", duration: 1 },
    scrollTrigger: { trigger: ".opening", start: "top top", endTrigger: ".hero", end: "bottom 26%", scrub: true },
  })
    .to(".hero h1", { yPercent: -32, scale: .95 }, 0)
    .to(".sky .glint", { y: i => -46 - 12 * i }, 0)
    .to(".trail", { yPercent: -25 }, 0)
    .from(".window", { transformPerspective: 1450, transformOrigin: "50% 0%", rotationX: 3,
      scale: .961, y: 10, ease: "power1.out" }, 0);

  gsap.from(".lights i", { scale: .9, stagger: .08, duration: .5, ease: "power2.out" });
  reveal(".hint").from(".hint svg", { y: 6, rotation: -18, transformOrigin: "center" });
}

function chapters(root: HTMLElement, signal: AbortSignal) {
  root.querySelectorAll(".chapter-copy").forEach(copy => {
    reveal(copy).from(copy.querySelectorAll(":scope > :not(.scout)"), {
      y: 18, stagger: .09, duration: .88, clearProps: "transform",
    });
  });
  animateBento(root, signal);
  animateLineup(root.querySelector(".lineup")!, signal);
  reveal(".studio-intro h2")
    .from(".studio-intro > :not(.lineup)", { y: 16, stagger: .09, clearProps: "transform" })
    .from(".studio-intro .button svg", { x: -10, opacity: 0 }, .48);

  animateFaq(root, signal);
  reveal(".start h2").from(".start h2, .start > p", { y: 14, stagger: .09 });
  reveal(".terminal")
    .from(".terminal", { scale: .99, y: 16, duration: .94, clearProps: "transform" })
    .from(".steps button", { y: 9, stagger: .08, duration: .65, ease: "power2.out", clearProps: "transform" }, .09)
    .from(".steps img", { rotation: -12, scale: .91, transformOrigin: "center", stagger: .11, ease: "back.out(1.25)" }, .2)
    .from(".shell-bar > svg", { x: -8, ease: "back.out(1.45)" }, .44);
}

export function Motion({ children }: { children: React.ReactNode }) {
  const root = useRef<HTMLDivElement>(null);
  useMotion(root, (element, signal) => {
    opening();
    chapters(element, signal);
  });
  return <div ref={root}>{children}</div>;
}

"use client";

import { useRef } from "react";
import { gsap } from "gsap";
import { ScrollTrigger } from "gsap/ScrollTrigger";
import { useGSAP } from "@gsap/react";
import { animateBento } from "./animateBento";
import { animateLineup } from "./lineup";

if (typeof window !== "undefined") gsap.registerPlugin(useGSAP, ScrollTrigger);

function opening() {
  gsap.timeline({ defaults: { ease: "power4.out", duration: .88 } })
    .from(".headline-line > span", { yPercent: 112, rotation: 8, transformOrigin: "0 100%", stagger: .068 })
    .from(".hero p", { y: 22, opacity: 0 }, .22)
    .from(".hero-actions", { y: 22, scale: .9, opacity: 0, ease: "back.out(1.7)" }, .31)
    .from(".trail", { strokeDashoffset: 140, opacity: 0, duration: 1.5 }, .12)
    .from(".sky .glint", { scale: 0, rotation: -130, stagger: .064, ease: "back.out(3)" }, .38)
    .from(".lights i", { scale: 0, stagger: .075, ease: "back.out(3)" }, .46);

  // The hero recedes as the demo levels out. Keep its controls in the normal
  // document flow and bind perspective directly to the scroll position.
  gsap.timeline({
    defaults: { ease: "none" },
    scrollTrigger: { trigger: ".opening", start: "top top", endTrigger: ".hero", end: "bottom 15%", scrub: true },
  })
    .to(".hero h1", { yPercent: -42, scale: .93, duration: 1 }, 0)
    .to(".sky .glint", { y: i => -52 - 15 * i, rotation: 145, stagger: .05 }, 0)
    .to(".trail", { yPercent: -28, opacity: 0, duration: .74 }, 0)
    .from(".window", { transformPerspective: 1450, transformOrigin: "50% 0%", rotationX: 7,
      scale: .958, y: 10, duration: .95, ease: "power1.out" }, 0);
}

// Reveal the scenery at the same point in the viewport as its 3D guide.
// Direct scrubbing keeps the sequence reversible on a trackpad.
function landing(trigger: string) {
  return gsap.timeline({ scrollTrigger: {
    trigger, start: "clamp(center 99%)", end: "clamp(center 48%)", scrub: true,
  } });
}

function chapters(root: HTMLElement, signal: AbortSignal) {
  root.querySelectorAll(".chapter-copy").forEach(copy => {
    gsap.from(copy.querySelectorAll(":scope > :not(.scout)"), {
      scrollTrigger: { trigger: copy, start: "top 88%", toggleActions: "play none none reset" },
      duration: .83, y: 46, stagger: .09, opacity: 0, ease: "power3.out", clearProps: "transform,opacity",
    });
  });
  animateBento(root, signal);
  animateLineup(root.querySelector(".lineup")!, signal);
  landing(".scout .guide")
    .from(".scout span", { yPercent: 65, scale: 0, rotation: -95, duration: .37, ease: "back.out(2.6)" }, .61);
  gsap.from(".questions details", { scrollTrigger: { trigger: ".questions", start: "top 88%", toggleActions: "play none none reset" },
    stagger: .062, y: 28, opacity: 0, duration: .65, ease: "power3.out" });
  gsap.timeline({ scrollTrigger: { trigger: ".start .guide", start: "center 84%", toggleActions: "play none none reset" } })
    .from(".start h2, .start > p", { y: 32, opacity: 0, duration: .75, stagger: .09, ease: "power3.out" })
    .from(".terminal", { transformPerspective: 1200, transformOrigin: "50% 100%", rotationX: -16,
      scale: .94, y: 52, duration: .82, ease: "power3.out" }, .15)
    .from(".steps button span", { scale: 0, duration: .54, stagger: .085, ease: "back.out(3)" }, .43);
}

export function Motion({ children }: { children: React.ReactNode }) {
  const root = useRef<HTMLDivElement>(null);

  useGSAP(() => {
    const media = gsap.matchMedia();
    media.add("(prefers-reduced-motion: no-preference)", () => {
      const events = new AbortController();
      opening();
      chapters(root.current!, events.signal);
      return () => events.abort();
    }, root);
    return () => media.revert();
  }, { scope: root });

  return <div ref={root}>{children}</div>;
}

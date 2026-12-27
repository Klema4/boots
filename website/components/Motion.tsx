"use client";

import { useRef } from "react";
import { gsap } from "gsap";
import { ScrollTrigger } from "gsap/ScrollTrigger";
import { useGSAP } from "@gsap/react";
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

function connect(root: HTMLElement) {
  const bloom = landing(".sprout .guide")
    .from(".sprout .orbit", { scale: .25, stagger: .12, duration: .6, ease: "power2.out" }, 0);
  root.querySelectorAll(".satellite").forEach((link, index) => {
    const theta = index * Math.PI / 4;
    // Spiral out from the center. A link is 17% wide on an orbit of radius 38%.
    const dx = Math.cos(theta), dy = Math.sin(theta);
    const start = index * .035;
    bloom.fromTo(link, { xPercent: -224 * dx, yPercent: -224 * dy, rotation: -75, scale: .15 },
      { xPercent: -110 * dx + 115 * dy, yPercent: -110 * dy - 115 * dx,
        rotation: -28, scale: .62, duration: .33, ease: "power1.in" }, start)
      .to(link, { xPercent: 0, yPercent: 0, rotation: 0, scale: 1, duration: .53, ease: "back.out(1.65)" }, start + .33);
  });
}

function chapters(root: HTMLElement, signal: AbortSignal) {
  root.querySelectorAll(".chapter-copy").forEach(copy => {
    gsap.from(copy.querySelectorAll(":scope > :not(.scout)"), {
      scrollTrigger: { trigger: copy, start: "top 88%", toggleActions: "play none none reset" },
      duration: .83, y: 46, stagger: .09, opacity: 0, ease: "power3.out", clearProps: "transform,opacity",
    });
  });
  landing(".nova .guide")
    .from(".nova .orbit", { scale: .32, rotation: -90, stagger: .12, duration: .62, ease: "power2.out" }, 0)
    .from(".nova .glint", { scale: 0, rotation: 150, duration: .37, stagger: .08, ease: "back.out(3)" }, .45)
    .from(".example", { yPercent: 72, rotation: -6, scale: .74, opacity: 0,
      transformOrigin: "70% 0", duration: .38, ease: "back.out(1.6)" }, .61);

  animateLineup(root.querySelector(".lineup")!, signal);
  connect(root);
  gsap.timeline({ scrollTrigger: { trigger: ".devices", start: "top 93%", end: "clamp(center 43%)", scrub: true } })
    .from(".phone", { transformPerspective: 1300, rotationY: -45, rotationX: 14, rotation: -23,
      yPercent: 23, scale: .8, duration: 1, ease: "power2.out" }, 0)
    .from(".phone p, .phone small", { y: 18, scale: .74, opacity: 0, stagger: .11,
      transformOrigin: "0 100%", ease: "back.out(1.7)", duration: .32 }, .22)
    .from(".discord", { x: 120, y: 54, rotation: 19, scale: .6, opacity: 0, duration: .38, ease: "back.out(2)" }, .77)
    .from(".devices .glint", { scale: 0, rotation: 135, duration: .42, stagger: .14 }, .38);
  gsap.timeline({ scrollTrigger: { trigger: ".server-art", start: "top 84%", toggleActions: "play none none reset" } })
    .from(".unit", { yPercent: -97, rotation: 8, opacity: 0, stagger: .16, duration: .83, ease: "back.out(1.65)", clearProps: "transform" })
    .from(".unit .avatar", { scale: .2, rotation: 80, ease: "elastic.out(1,.5)", duration: .82 }, .6);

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

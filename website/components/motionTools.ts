"use client";

import { type DependencyList, type RefObject } from "react";
import { useGSAP } from "@gsap/react";
import { gsap } from "gsap";
import { ScrollTrigger } from "gsap/ScrollTrigger";

if (typeof window !== "undefined") gsap.registerPlugin(useGSAP, ScrollTrigger);

// Bind selectors, timelines and listeners to this component and let the browser
// switch to a completely static layout even midway through an interaction.
export function useMotion<T extends HTMLElement>(
  scope: RefObject<T | null>,
  setup: (element: T, signal: AbortSignal) => void,
  dependencies: DependencyList = [],
) {
  useGSAP(() => {
    const media = gsap.matchMedia();
    media.add("(prefers-reduced-motion: no-preference)", () => {
      const events = new AbortController();
      setup(scope.current!, events.signal);
      return () => events.abort();
    }, scope);
    return () => media.revert();
  }, { scope, dependencies: [...dependencies], revertOnUpdate: true });
}

// Only the entrance is tied to scrolling. Each scene gets its full duration,
// including when the user jumps to a section or flicks through it on a phone.
export function reveal(trigger: Element | string) {
  return gsap.timeline({
    defaults: { duration: 1.15, ease: "power2.out" },
    scrollTrigger: { trigger, start: "clamp(top 96%)", toggleActions: "play none none reset" },
  });
}

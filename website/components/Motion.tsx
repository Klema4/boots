"use client";

import { useRef } from "react";
import { gsap } from "gsap";
import { ScrollTrigger } from "gsap/ScrollTrigger";
import { useGSAP } from "@gsap/react";

if (typeof window !== "undefined") gsap.registerPlugin(useGSAP, ScrollTrigger);

export function Motion({ children }: { children: React.ReactNode }) {
  const root = useRef<HTMLDivElement>(null);

  useGSAP(() => {
    const media = gsap.matchMedia();
    media.add("(prefers-reduced-motion: no-preference)", () => {
      gsap.timeline({ defaults: { ease: "power3.out", duration: .75 } })
        .from(".hero h1, .hero p, .hero-actions", { y: 18, stagger: .08, clearProps: "transform" })
        .from(".sky .glint", { scale: .2, rotation: -40, stagger: .07, ease: "back.out(2)" }, .06)
        .from(".trail", { strokeDashoffset: 90, autoAlpha: .15, duration: 1.4 }, .1)
        .from(".window", { y: 30, duration: .85, clearProps: "transform" }, .05);

      root.current!.querySelectorAll(".chapter-copy:not(:has(.guide)), .questions, .terminal").forEach(element => {
        gsap.from(element, {
          scrollTrigger: { trigger: element, start: "top 94%", once: true },
          duration: .65, y: 32, ease: "power3.out", clearProps: "transform",
        });
      });
      gsap.from(".lineup svg", {
        scrollTrigger: { trigger: ".lineup", start: "top 88%", once: true },
        y: 30, rotation: -24, duration: .6, stagger: .06, ease: "back.out(2)",
      });
      gsap.timeline({ scrollTrigger: { trigger: ".devices", start: "top 90%", end: "center center", scrub: .6 } })
        .from(".phone", { y: 60, rotation: -18, ease: "none" })
        .from(".discord", { x: 65, y: 26, rotation: 12, autoAlpha: 0, ease: "power1.out" }, "<.2");
      gsap.from(".unit", {
        scrollTrigger: { trigger: ".server-art", start: "top 88%", once: true },
        y: -56, stagger: .12, duration: .78, ease: "back.out(1.7)", clearProps: "transform",
      });
      gsap.from(".satellite", {
        scrollTrigger: { trigger: ".sprout", start: "top 80%", once: true },
        scale: .6, duration: .55, stagger: .07, ease: "back.out(2)", clearProps: "transform",
      });
    }, root);
    return () => media.revert();
  }, { scope: root });

  return <div ref={root}>{children}</div>;
}

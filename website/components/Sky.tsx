"use client";

import { useEffect, useRef } from "react";
import { crew } from "./crew";
import { chapters } from "./Guide";

export function Sky() {
  const stage = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const host = stage.current!;
    const reduced = window.matchMedia("(prefers-reduced-motion: reduce)");
    let dispose: (() => void) | undefined;
    let mounted = true;
    async function start() {
      if (reduced.matches) {
        dispose?.();
        dispose = undefined;
        return;
      }
      const { animate } = await import("./scene");
      if (mounted && !reduced.matches && !dispose) dispose = animate(host);
    }
    start();
    reduced.addEventListener("change", start);
    return () => {
      mounted = false;
      reduced.removeEventListener("change", start);
      dispose?.();
    };
  }, []);

  return (
    <div className="sky" ref={stage}>
      <svg aria-hidden="true" className="trail left" viewBox="0 0 310 160" fill="none">
        <path d="M-12 156C53 166 157 137 149 90C142 43 79 82 110 112C152 153 240 110 291 12" />
      </svg>
      <svg aria-hidden="true" className="trail right" viewBox="0 0 310 160" fill="none">
        <path d="M2 142C62 80 132 137 174 104C208 77 165 44 156 78C146 120 261 107 327 7" />
      </svg>
      <i className="glint g1" /><i className="glint g2" /><i className="glint g3" />
      <i className="glint g4" /><i className="glint g5" /><i className="glint g6" />
      {chapters.map((chapter, i) => {
        const { shape, name } = crew[i];
        return (
          <div key={shape} data-shape={shape} style={{ backgroundImage: `url(/${shape}.webp)` }}>
            <a href={"#" + chapter} aria-label={name + " — " + ["Get started", "Features", "Connectors", "FAQ"][i]}>
              <span>{name}</span>
            </a>
          </div>
        );
      })}
    </div>
  );
}

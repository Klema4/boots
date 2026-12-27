"use client";

import { useRef, useState } from "react";
import { IconArrowBackUp, IconArrowForwardUp, IconArrowsShuffle, IconCheck, IconDownload,
  IconPlayerPauseFilled, IconPlayerPlayFilled } from "@tabler/icons-react";
import { gsap } from "gsap";
import { Avatar } from "../../../components/Avatar";
import { useMotion } from "../../../components/motionTools";
import { colors, shapes, faces } from "../../../../assets/avatars.json";
import "./studio.css";

const expressions = ["classic", ...faces.map(face => face.slug)];
const pick = <T,>(choices: T[]) => choices[Math.floor(Math.random() * choices.length)];
const initial = { shape: "hexagon", color: colors.find(swatch => swatch.name === "Amber")!, expression: "classic" };
type Design = typeof initial;

export function Studio() {
  const [{ entries, cursor }, setHistory] = useState({ entries: [initial], cursor: 0 });
  const [paused, setPaused] = useState(false);
  const design = entries[cursor];
  const { shape, color, expression } = design;
  const studio = useRef<HTMLDivElement>(null);
  const preview = useRef<HTMLDivElement>(null);

  function change(patch: Partial<Design>) {
    const next = { ...design, ...patch };
    if (shape === next.shape && color === next.color && expression === next.expression) return;
    const history = entries.slice(Math.max(0, cursor - 49), cursor + 1);
    setHistory({ entries: [...history, next], cursor: history.length });
  }

  function shuffle() {
    change({
      shape: pick(shapes.filter(item => item.slug !== shape)).slug,
      color: pick(colors.filter(item => item !== color)),
      expression: pick(expressions.filter(face => face !== expression)),
    });
  }

  useMotion(studio, () => {
    gsap.from(".customize fieldset", { y: 12, duration: .65, stagger: .08, ease: "power2.out", clearProps: "transform" });
    gsap.from(".preview .glint", { rotation: -42, scale: .6, duration: .9, stagger: .12, ease: "back.out(1.25)" });
  });

  // Keep the SVG itself free of motion attributes so downloads are always still.
  useMotion(preview, (stage, signal) => {
    if (paused) return;
    gsap.to(".floating", { y: -8, rotation: 2, duration: 2.8, ease: "sine.inOut", yoyo: true, repeat: -1 });
    gsap.to(".ground", { scaleX: .84, opacity: .48, duration: 2.8, ease: "sine.inOut", yoyo: true, repeat: -1 });
    if (!matchMedia("(hover: hover) and (pointer: fine)").matches) return;
    const tilt = gsap.quickTo(".tilt", "rotation", { duration: .54, ease: "power2.out" });
    const lift = gsap.quickTo(".tilt", "y", { duration: .54, ease: "power2.out" });
    stage.addEventListener("pointermove", e => {
      const box = stage.getBoundingClientRect();
      tilt(((e.clientX - box.left) / box.width - .5) * 16);
      lift(((e.clientY - box.top) / box.height - .5) * 16);
    }, { signal });
    stage.addEventListener("pointerleave", () => { tilt(0); lift(0); }, { signal });
  }, [paused]);

  useMotion(preview, () => {
    if (!paused) gsap.from(".reaction", { scale: .94, y: 4, rotation: -3, transformOrigin: "50% 80%",
      duration: .55, ease: "back.out(1.35)", clearProps: "transform" });
  }, [shape, expression, paused]);

  function download() {
    const svg = preview.current!.querySelector(".avatar")!.cloneNode(true) as SVGElement;
    svg.setAttribute("width", "512");
    svg.setAttribute("height", "512");
    svg.setAttribute("viewBox", "-2 -2 68 68");
    const link = document.createElement("a");
    const blob = new Blob([new XMLSerializer().serializeToString(svg)], { type: "image/svg+xml" });
    link.download = `boots-${shape}-${color.name.toLowerCase()}-${expression}.svg`;
    link.href = URL.createObjectURL(blob);
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 1000);
  }

  return (
    <div className="studio" ref={studio}>
      <div className="design">
        <div className="preview" ref={preview} data-paused={paused}>
          <div className="studio-tools">
            <button type="button" aria-label="Undo" title="Undo" disabled={!cursor}
              onClick={() => setHistory({ entries, cursor: cursor - 1 })}><IconArrowBackUp /></button>
            <button type="button" aria-label="Redo" title="Redo" disabled={cursor === entries.length - 1}
              onClick={() => setHistory({ entries, cursor: cursor + 1 })}><IconArrowForwardUp /></button>
            <button type="button" className="preview-toggle" aria-label={paused ? "Play preview" : "Pause preview"}
              onClick={() => setPaused(!paused)}>{paused ? <IconPlayerPlayFilled /> : <IconPlayerPauseFilled />}</button>
          </div>
          <div className="stage" aria-hidden="true">
            <i className="glint" /><i className="glint" /><i className="glint" />
            <div className="ground" />
            <div className="floating"><div className="tilt"><div className="reaction">
              <Avatar shape={shape} color={color.hex} expression={expression} />
            </div></div></div>
          </div>
          <p aria-live="polite">{color.name} · {shape.replace("_", " ")} · {expression}</p>
        </div>
        <div className="studio-actions">
          <button className="button light" onClick={shuffle}><IconArrowsShuffle size={20} /> Shuffle</button>
          <button className="button" onClick={download}><IconDownload size={20} /> Save SVG</button>
        </div>
      </div>
      <div className="customize">
        <fieldset><legend>Shape <span>{shape.replace("_", " ")}</span></legend>
          {shapes.map(({slug}) => <button key={slug} title={slug.replace("_", " ")}
            aria-label={slug.replace("_", " ")} aria-pressed={slug === shape} onClick={() => change({ shape: slug })}>
            <Avatar shape={slug} color={color.hex} />
          </button>)}
        </fieldset>
        <fieldset className="color"><legend>Color <span>{color.name}</span></legend>
          {colors.map(swatch => <button key={swatch.hex} title={swatch.name}
            aria-label={swatch.name} aria-pressed={swatch === color} onClick={() => change({ color: swatch })}>
            <span style={{background: swatch.hex}}>{swatch === color && <IconCheck size={18} />}</span>
          </button>)}
        </fieldset>
        <fieldset><legend>Face <span>{expression}</span></legend>
          {expressions.map(face => <button key={face} title={face} aria-label={face}
            aria-pressed={expression === face} onClick={() => change({ expression: face })}>
            <Avatar shape={shape} color={color.hex} expression={face} />
          </button>)}
        </fieldset>
      </div>
    </div>
  );
}

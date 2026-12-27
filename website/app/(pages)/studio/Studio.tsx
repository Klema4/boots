"use client";

import { useRef, useState } from "react";
import { IconArrowsShuffle, IconCheck, IconDownload } from "@tabler/icons-react";
import { Avatar } from "../../../components/Avatar";
import { colors, shapes, faces } from "../../../../assets/avatars.json";

const expressions = ["classic", ...faces.map(face => face.slug)];
const pick = <T,>(choices: T[]) => choices[Math.floor(Math.random() * choices.length)];

export function Studio() {
  const [shape, setShape] = useState("hexagon");
  const [color, setColor] = useState(colors.find(swatch => swatch.name === "Amber")!);
  const [expression, setExpression] = useState("classic");
  const preview = useRef<HTMLDivElement>(null);

  function shuffle() {
    setShape(pick(shapes).slug);
    setColor(pick(colors));
    setExpression(pick(expressions));
  }
  function download() {
    const svg = preview.current!.querySelector("svg")!.cloneNode(true) as SVGElement;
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
    <div className="studio">
      <div className="design">
        <div className="preview" ref={preview}>
          <div key={shape + expression}><Avatar shape={shape} color={color.hex} expression={expression} /></div>
          <p aria-live="polite">{color.name} · {shape.replace("_", " ")} · {expression}</p>
        </div>
        <div className="studio-actions">
          <button className="button light" onClick={shuffle}><IconArrowsShuffle size={20} /> Shuffle</button>
          <button className="button" onClick={download}><IconDownload size={20} /> Save SVG</button>
        </div>
      </div>
      <div className="customize">
        <fieldset><legend>Shape</legend>
          {shapes.map(({slug}) => <button key={slug} title={slug.replace("_", " ")}
            aria-label={slug.replace("_", " ")} aria-pressed={slug === shape} onClick={() => setShape(slug)}>
            <Avatar shape={slug} color={color.hex} />
          </button>)}
        </fieldset>
        <fieldset className="color"><legend>Color</legend>
          {colors.map(swatch => <button key={swatch.hex} title={swatch.name}
            aria-label={swatch.name} aria-pressed={swatch === color} onClick={() => setColor(swatch)}>
            <span style={{background: swatch.hex}}>{swatch === color && <IconCheck size={18} />}</span>
          </button>)}
        </fieldset>
        <fieldset><legend>Face</legend>
          {expressions.map(face => <button key={face} title={face} aria-label={face}
            aria-pressed={expression === face} onClick={() => setExpression(face)}>
            <Avatar shape={shape} color={color.hex} expression={face} />
          </button>)}
        </fieldset>
      </div>
    </div>
  );
}

import Link from "next/link";
import catalog from "../../assets/avatars.json";

export const shapes = catalog.shapes;

export function Avatar({ shape, color, tilted = false, expression = "classic" }: {
  shape: string;
  color: string;
  tilted?: boolean;
  expression?: string;
}) {
  const { curves, face, tilt } = shapes.find(s => s.slug === shape)!;
  const drawing = catalog.faces.find(face => face.slug === expression);
  const path = "M" + curves.at(-1)!.slice(-2).join(" ") + "C" + curves.flat().join(" ") + "Z";
  return (
    <svg viewBox="0 0 64 64" aria-hidden="true" className="avatar">
      <g transform={tilted ? `rotate(${tilt} 32 32)` : undefined}>
        <path d={path} fill={color} />
        <g transform={`translate(${face.join(" ")})`} fill="#0d0e16">
          {drawing ? (
            <>
              {drawing.eyes.map(([x, y, w, h], i) => <rect key={i} x={x - w/2} y={y - h/2}
                width={w} height={h} rx={Math.min(w, h)/2} />)}
              {drawing.lines.map(([a, b, c, d, x, y], i) => <path key={i}
                d={`M${a} ${b}Q${c} ${d} ${x} ${y}`} stroke="#0d0e16" strokeWidth="2.8" strokeLinecap="round" fill="none" />)}
            </>
          ) : (
            <g className="eyes">
              <rect x="-10.5" y="-7.5" rx="3.5" width="7" height="15" />
              <rect x="3.5" y="-7.5" rx="3.5" width="7" height="15" />
            </g>
          )}
        </g>
      </g>
    </svg>
  );
}

export function Wordmark() {
  return <Link className="wordmark" href="/"><Avatar shape="hexagon" tilted color="#ff9010" />Boots</Link>;
}

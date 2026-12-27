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
  // The surprised face uses a third oval for the mouth. Sleepy and laughing
  // faces draw their lids with curves instead of ovals.
  const lids = expression === "sleepy" ? 2 : expression === "laugh" ? 4 : 0;
  const ovals = drawing?.eyes.map(([x, y, w, h], i) => <rect key={i} x={x - w/2} y={y - h/2}
    width={w} height={h} rx={Math.min(w, h)/2} />);
  const curvesOnFace = drawing?.lines.map(([a, b, c, d, x, y], i) => <path key={i}
    d={`M${a} ${b}Q${c} ${d} ${x} ${y}`} stroke="#0d0e16" strokeWidth="2.8" strokeLinecap="round" fill="none" />);
  const path = "M" + curves.at(-1)!.slice(-2).join(" ") + "C" + curves.flat().join(" ") + "Z";
  return (
    <svg viewBox="0 0 64 64" aria-hidden="true" className="avatar">
      <g transform={tilted ? `rotate(${tilt} 32 32)` : undefined}>
        <path d={path} fill={color} />
        <g transform={`translate(${face.join(" ")})`} fill="#0d0e16">
          <g className="expression">
            <g className={lids ? "lids" : "eyes"}>
              {drawing ? <>{ovals?.slice(0, 2)}{curvesOnFace?.slice(0, lids)}</> : <>
                <rect x="-10.5" y="-7.5" rx="3.5" width="7" height="15" />
                <rect x="3.5" y="-7.5" rx="3.5" width="7" height="15" />
              </>}
            </g>
            {ovals?.slice(2)}
            {curvesOnFace?.slice(lids)}
          </g>
        </g>
      </g>
    </svg>
  );
}

export function Wordmark() {
  return <Link className="wordmark" href="/"><Avatar shape="hexagon" tilted color="#ff9010" />Boots</Link>;
}

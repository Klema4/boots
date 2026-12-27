import { pageMetadata } from "../../metadata";
import { Studio } from "./Studio";

export const metadata = pageMetadata(
  "/studio/",
  "Bot studio · Boots",
  "Design your own Boots avatar. Choose a shape, color and expression, then save your bot as an SVG.",
);

export default function StudioPage() {
  return (
    <>
      <div className="page-title">
        <h1>Bot studio</h1>
        <p>Design an avatar with the shapes, colors and faces from Boots.</p>
      </div>
      <Studio />
    </>
  );
}

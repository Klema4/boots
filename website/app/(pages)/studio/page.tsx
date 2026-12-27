import { Studio } from "./Studio";

export const metadata = { title: "Bot studio · Boots" };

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

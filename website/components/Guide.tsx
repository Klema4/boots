import { crew } from "./crew";

export const chapters = ["start", "features", "connectors", "faq"];

export function Guide({ name }: { name: string }) {
  const { shape } = crew.find(bot => bot.name === name)!;
  return <button type="button" className="guide" data-guide={shape} aria-label={`Animate ${name}`} disabled
    style={{ backgroundImage: `url(/${shape}.webp)` }} />;
}

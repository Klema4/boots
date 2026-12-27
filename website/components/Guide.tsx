import { crew } from "./crew";

export const chapters = ["start", "features", "connectors", "faq"];

export function Guide({ name }: { name: string }) {
  const { shape } = crew.find(bot => bot.name === name)!;
  return <div className="guide" data-guide={shape} aria-hidden="true"
    style={{ backgroundImage: `url(/${shape}.webp)` }} />;
}

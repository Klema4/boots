import Link from "next/link";
import { IconArrowUpRight, IconPlus } from "@tabler/icons-react";
import { Guide } from "./Guide";

const questions = [
  ["What does Boots cost?", "Boots is free under the Apache 2.0 license. You cover any hosting costs and model usage. You can run the server on hardware you already own."],
  ["Where do my chats live?", "Your Boots server stores your conversations. To generate a reply, the model provider you choose receives relevant context, which can include earlier messages, memories and attachments."],
  ["Which models can I use?", "Connect OpenRouter on your server or use a signed-in Codex, Claude Code or Antigravity account on your desktop for private chats. Shared bots and scheduled AI tasks use the server’s OpenRouter key."],
  ["Do I need a powerful computer?", "The server can run on a 64-bit Linux machine, including a Raspberry Pi 3 or newer. Model providers handle the work of generating replies. Keep your server on so routines can run on time."],
  ["Can I share a bot?", "Yes. Invite people to your server, then choose which bots to share. Shared bots include their chats, so keep personal conversations with a private bot."],
  ["Where can I chat with my bots?", "The desktop app runs on macOS, Windows and Linux. You can also pair Android phones and iPhones or connect your own Discord app."],
];

export function Faq() {
  return (
    <section className="faq" id="faq" aria-labelledby="questions-title">
      <div className="chapter-copy">
        <div>
          <h2 id="questions-title">Any questions?</h2>
          <Link href="/docs/">Read the guides <IconArrowUpRight size={19} /></Link>
        </div>
        <div className="scout">
          <Guide name="Scout" />
          <span aria-hidden="true">?</span><span aria-hidden="true">?</span>
        </div>
      </div>
      <div className="questions">
        {questions.map(([question, answer]) => (
          <details key={question}>
            <summary>{question}<span className="expand"><IconPlus size={20} /></span></summary>
            <div className="answer"><div><p>{answer}</p></div></div>
          </details>
        ))}
      </div>
    </section>
  );
}

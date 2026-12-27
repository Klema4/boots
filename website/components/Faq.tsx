import Link from "next/link";
import { IconArrowUpRight, IconPlus } from "@tabler/icons-react";
import { Guide } from "./Guide";

const questions = [
  {
    question: "What does Boots cost?",
    answer: <>Boots is free and open source under the Apache 2.0 license. You pay for any hosting and model usage. You can use hardware you already own and <Link href="/docs/models/">try a private chat without an API key</Link>.</>,
  },
  {
    question: "Do I need a powerful computer?",
    answer: <>A Raspberry Pi 3 or newer running 64-bit Linux can host the <Link href="/docs/start/">Boots server</Link> when a model provider generates replies. Running models locally or giving bots their own computers takes extra CPU, memory and disk space.</>,
  },
  {
    question: "Does each bot get its own computer?",
    answer: <>It’s optional. An admin connects one Linux host, then each private bot can wake its own virtual machine with QEMU/KVM or its own Docker container. The bots keep separate files. You can <Link href="/docs/computers/">set up a host</Link> once for the whole server.</>,
  },
  {
    question: "Can a bot move my mouse or see my screen?",
    answer: <>The computer tool works on the bot’s Linux desktop. A model that understands images can see screenshots of that desktop, click and type there. Use <strong>Take control</strong> to pause new bot actions. Keep sensitive data out of the <Link href="/docs/computers/#desktop">bot’s desktop</Link>.</>,
  },
  {
    question: "What happens when a bot’s computer sleeps?",
    answer: <>The bot’s apps close. Files saved in <code>/work</code> return the next time it wakes up. The desktop and home folder reset, so ask the bot to save anything you need in its workspace.</>,
  },
  {
    question: "Can my bot browse the web?",
    answer: <>Bot computers start offline. With Docker, an admin can <Link href="/docs/computers/#web">allow public HTTPS</Link> for all private bots on the server. QEMU/KVM computers stay offline. You can still use <Link href="/docs/connectors/">connectors</Link> in chat to reach services you choose.</>,
  },
  {
    question: "Which models can I use?",
    answer: <>For private chats, connect a personal API account, use a signed-in desktop provider like Codex or Claude Code, or run a model with Ollama or LM Studio. Shared bots, Discord and scheduled AI tasks use the server’s OpenRouter key. <Link href="/docs/models/">Choose a model</Link>.</>,
  },
  {
    question: "Where do my chats live?",
    answer: <>Your Boots server stores your conversations, even if you run a model locally. The provider you choose receives relevant context, which can include earlier messages, memories, attachments and tool results. Switching providers can send that context to the new one.</>,
  },
  {
    question: "Can I see what my bot remembers?",
    answer: <>Yes. On desktop, right-click your bot and choose <strong>Memory</strong>. Search the saved notes, correct a detail or delete a fact. Check the <Link href="/docs/memory/">scope of a memory</Link> before editing it. Some notes apply to all your private bots.</>,
  },
  {
    question: "How do I give a bot an API key?",
    answer: <>Use <Link href="/docs/vault/">Vault</Link> in a private chat. A saved key starts with bot access off. You can let the bot read a specific JSON report and review the destination before granting access. Keep the key itself out of chat.</>,
  },
  {
    question: "Will routines run with my laptop closed?",
    answer: <>Yes, if your Boots server stays on elsewhere. Simple reminders run without a model once scheduled. A task like a weekly calendar summary needs a server key and a connected calendar. <Link href="/docs/routines/">Schedule a routine</Link>.</>,
  },
  {
    question: "Can I share a bot?",
    answer: <>Yes. Invite people to your server, then <Link href="/docs/sharing/">choose who can use the bot</Link>. They can read its full chat history, attachments and bot memories. Start a fresh bot if you want to keep those private. Shared bots can’t use bot computers or Vault.</>,
  },
  {
    question: "Where can I chat with my bots?",
    answer: <>Boots runs on macOS, Windows, Linux, Android and iPhone. Pair devices with the same account to pick up a chat where you left off. You can also <Link href="/docs/devices/">connect your own Discord app</Link>.</>,
  },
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
        {questions.map(({ question, answer }) => (
          <details key={question}>
            <summary>{question}<span className="expand"><IconPlus size={20} /></span></summary>
            <div className="answer"><div><p>{answer}</p></div></div>
          </details>
        ))}
      </div>
    </section>
  );
}

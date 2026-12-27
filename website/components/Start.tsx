"use client";

import { useRef, useState } from "react";
import { IconArrowUpRight, IconCheck, IconCopy } from "@tabler/icons-react";
import { reveal, useMotion } from "./motionTools";
import { Guide } from "./Guide";

const steps = [
  {
    title: "Run the server",
    text: "Install Git and Rust 1.100 or newer. In setup, use http://127.0.0.1:8080 for a local test. Keep the pairing code and leave the server running.",
    code: "git clone https://github.com/Klema4/boots.git\ncd boots\ncargo run -p boots-server -- setup\ncargo run -p boots-server",
    link: "/docs/start/",
    label: "Server guide",
  },
  {
    title: "Open the app",
    text: "Check the desktop requirements for your OS. In another terminal, run this from the boots folder. You can also build the app for Android or iPhone.",
    code: "cargo run -p boots-gpui",
    link: "https://github.com/Klema4/boots/blob/main/docs/development.md#desktop-app",
    label: "Desktop requirements",
  },
  {
    title: "Pair devices",
    text: "Enter the server address and pairing code in the desktop app. The code works once for 15 minutes. To get a new one, run this in the boots folder.",
    code: "cargo run -p boots-server -- pair",
    link: "/docs/devices/",
    label: "Pairing guide",
  },
];

export function Start() {
  const [index, setIndex] = useState(0);
  const [feedback, setFeedback] = useState("");
  const step = steps[index];
  const instructions = useRef<HTMLDivElement>(null);
  useMotion(instructions, pane => {
    reveal(pane)
      .from("p, .command", { opacity: .2, y: 10, stagger: .12, duration: .84 })
      .from("pre", { x: -10, opacity: .3, duration: .91 }, .19)
      .from(".command button", { scale: .76, opacity: 0 }, .31)
      .from(".step-links a", { y: 9, opacity: 0, stagger: .13 }, .32);
  }, [index]);

  async function copy() {
    try {
      await navigator.clipboard.writeText(step.code);
      setFeedback("Copied");
    } catch {
      setFeedback("Select the code to copy it manually");
    }
  }

  return (
    <section className="start" id="start">
      <Guide name="Boots" />
      <h2>Run Boots yourself.</h2>
      <p>Boots is free and open source. Here’s how to run it locally.</p>
      <div className="terminal">
        <div className="steps">
          {steps.map(({title}, i) =>
            <button key={title} aria-pressed={i === index} onClick={() => { setIndex(i); setFeedback(""); }}>
              <span>{i + 1}</span> {title}
            </button>
          )}
        </div>
        <div ref={instructions} className="instructions">
          <p>{step.text}</p>
          <div className="command">
            <pre><code>{step.code}</code></pre>
            <button aria-label="Copy command" title="Copy command" onClick={copy}>
              {feedback === "Copied" ? <IconCheck /> : <IconCopy />}
            </button>
          </div>
          <div className="step-links">
            <a href={step.link}>{step.label}<IconArrowUpRight size={16} /></a>
            {index === 1 && <a href="https://github.com/Klema4/boots/tree/main/mobile#boots-for-android-and-iphone">Mobile guide<IconArrowUpRight size={16} /></a>}
            <span role="status">{feedback}</span>
          </div>
        </div>
      </div>
    </section>
  );
}

"use client";

import { useRef, useState } from "react";
import { IconArrowUpRight, IconCheck, IconCopy, IconDeviceDesktop, IconDeviceMobile, IconServer2, IconTerminal2 } from "@tabler/icons-react";
import { reveal, useMotion } from "./motionTools";
import { Guide } from "./Guide";
import "./start.css";

const steps = [
  {
    title: "Run the server", icon: IconServer2,
    text: "Install Git and Rust 1.100 or newer. For a local test, use http://127.0.0.1:8080 during setup. Save the pairing code and leave the server running.",
    code: "git clone https://github.com/Klema4/boots.git\ncd boots\ncargo run -p boots-server -- setup\ncargo run -p boots-server",
    link: "/docs/start/",
    label: "Server guide",
  },
  {
    title: "Open the app", icon: IconDeviceDesktop,
    text: "Check the desktop requirements for your OS. Open a second terminal in the boots folder and start the desktop app.",
    code: "cargo run -p boots-gpui",
    link: "https://github.com/Klema4/boots/blob/main/docs/development.md#desktop-app",
    label: "Desktop requirements",
  },
  {
    title: "Pair devices", icon: IconDeviceMobile,
    text: "Enter the server address and pairing code in the app. Each code works once and expires in 15 minutes. Run this in the boots folder if you need a new code.",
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
      .from(".step-text", { y: 9, duration: .81 })
      .from(".command code", { y: 9, x: -7, stagger: .13, ease: "back.out(1.35)", duration: .92 }, .06)
      .from(".command button svg", { rotation: -32, scale: .7, transformOrigin: "center" }, .16)
      .from(".step-links a", { y: 8, stagger: .13 }, .22);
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
        <div className="steps" role="group" aria-label="Installation steps">
          {steps.map(({title, icon: Icon}, i) =>
            <button type="button" key={title} aria-pressed={i === index} aria-controls="setup-instructions"
              onClick={() => { setIndex(i); setFeedback(""); }}>
              <span><Icon size={28} /></span>
              <small>Step {i + 1}</small>
              <strong>{title}</strong>
            </button>
          )}
        </div>
        <div ref={instructions} className="instructions" id="setup-instructions">
          <p aria-live="polite" className="step-text">{step.text}</p>
          <div className="command">
            <div className="shell-bar">
              <IconTerminal2 size={19} /> Terminal
              <button aria-label="Copy command" type="button" onClick={copy}>
                {feedback === "Copied" ? <IconCheck /> : <IconCopy />}
                {feedback === "Copied" ? "Copied" : "Copy"}
              </button>
            </div>
            <pre>{step.code.split("\n").map(line =>
              <code key={line}><b>{line.split(" ")[0]}</b>{line.slice(line.indexOf(" "))}{"\n"}</code>
            )}</pre>
          </div>
          <div className="step-links">
            <a href={step.link}>{step.label}<IconArrowUpRight size={17} /></a>
            {index === 1 && <a href="https://github.com/Klema4/boots/tree/main/mobile#boots-for-android-and-iphone">Mobile guide<IconArrowUpRight size={17} /></a>}
            <span role="status">{feedback !== "Copied" && feedback}</span>
          </div>
        </div>
      </div>
    </section>
  );
}

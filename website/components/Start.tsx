"use client";

import { useRef, useState } from "react";
import Image from "next/image";
import { IconArrowUpRight } from "@tabler/icons-react";
import { gsap } from "gsap";
import { useMotion } from "./motionTools";
import { ServerCommand } from "./ServerCommand";
import { apps, repo } from "./releases";
import { Guide } from "./Guide";
import "./start.css";

const steps = [
  {
    title: "Install server", bot: "hexagon",
    text: "Paste this line into the terminal on your 64-bit Linux server. The installer can set up Docker for you. Choose how to connect, then keep the QR code handy.",
    action: <ServerCommand />,
    link: "/docs/start/",
    label: "Step-by-step guide",
  },
  {
    title: "Get the app", bot: "cat",
    text: "Download Boots for your computer or phone. On Linux, pick DEB for Debian or Ubuntu. On iPhone, sign the IPA before installing.",
    action: <div className="app-choices">
      {apps.map(({ name, icon: Icon, files }) => files.map(([label, file]) =>
        <a key={file} className="button" href={`${repo}/releases/latest/download/${file}`}>
          <Icon size={20} aria-hidden />{name}{files.length > 1 && " · " + label}
        </a>
      ))}
    </div>,
    link: "/docs/start/#apps",
    label: "App installation guide",
  },
  {
    title: "Pair devices", bot: "flower",
    text: "Scan the QR code on your phone or enter the server address and code on desktop. Each code works once for 15 minutes. Need a new admin code? Run this on your server.",
    action: <ServerCommand key="pair" command="~/boots/boots pair" />,
    link: "/docs/start/#pair",
    label: "Pairing guide",
  },
];

export function Start() {
  const [index, setIndex] = useState(0);
  const step = steps[index];
  const instructions = useRef<HTMLDivElement>(null);
  useMotion(instructions, () => {
    gsap.from(".step-text, .command code, .app-choices a, .step-links a", {
      y: 5, duration: .28, ease: "power2.out", stagger: .03, clearProps: "transform",
    });
  }, [index]);

  return (
    <section className="start" id="start" tabIndex={-1} onFocus={event => {
      if (event.target === event.currentTarget) setIndex(0);
    }}>
      <Guide name="Boots" />
      <h2>Install the server in one line.</h2>
      <p>Run Boots on a home server, a Raspberry Pi or a VPS. Then pair your devices.</p>
      <div className="terminal">
        <div className="steps" role="group" aria-label="Installation steps">
          {steps.map(({title, bot}, i) =>
            <button type="button" key={title} aria-pressed={i === index} aria-controls="setup-instructions"
              onClick={() => setIndex(i)}>
              <span><Image src={`/${bot}.webp`} width={56} height={56} alt="" /></span>
              <small>Step {i + 1}</small>
              <strong>{title}</strong>
            </button>
          )}
        </div>
        <div ref={instructions} className="instructions" id="setup-instructions">
          <p aria-live="polite" className="step-text">{step.text}</p>
          {step.action}
          <div className="step-links">
            <a href={step.link}>{step.label}<IconArrowUpRight size={17} /></a>
            {index === 0 && <a href={repo + "/blob/main/scripts/install.sh"}>Read the script<IconArrowUpRight size={17} /></a>}
            {index === 2 && <a href="/docs/models/">Choose a model<IconArrowUpRight size={17} /></a>}
          </div>
        </div>
      </div>
    </section>
  );
}

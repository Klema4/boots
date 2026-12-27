"use client";

import { useState } from "react";
import { IconArrowsExchange, IconBrain, IconClock, IconDeviceDesktop, IconChevronRight } from "@tabler/icons-react";
import { Guide } from "./Guide";

const features = [
  {
    icon: IconBrain,
    title: "Personal memory",
    description: "Choose a face, a model and instructions for each bot. Tell it what to remember for next time.",
    example: "I remember you like short subject lines. How about “Fresh from the kiln”?",
  },
  {
    icon: IconClock,
    title: "Scheduled routines",
    description: "Ask for a one-time reminder or a regular update. Your server keeps the schedule even when your laptop is closed.",
    example: "I’ll send you a list of unfinished drafts here every Friday at 3 PM.",
  },
  {
    icon: IconArrowsExchange,
    title: "Bot conversations",
    description: "Have one bot ask another for a second opinion. Open their exchange to read the whole conversation.",
    example: "Scout checked the weather for me. Let’s move the pottery class indoors.",
  },
  {
    icon: IconDeviceDesktop,
    title: "A computer of their own",
    description: "Give a private bot its own Linux environment. Watch it work in a live desktop and take control whenever you like.",
    example: "I opened the newsletter on my desktop. The headline wraps nicely on a phone.",
  },
];

export function Features() {
  const [active, setActive] = useState(0);
  return (
    <section className="chapter features" id="features">
      <div className="chapter-copy">
        <h2>Give each bot<br /> a job.</h2>
        <div className="feature-list">
          {features.map(({ icon: Icon, title, description }, index) => (
            <button key={title} aria-expanded={index === active} onClick={() => setActive(index)}>
              <span><Icon stroke={1.75} />{title}<IconChevronRight size={19} /></span>
              {index === active && <p>{description}</p>}
            </button>
          ))}
        </div>
      </div>
      <div className="nova stage">
        <div className="orbit" />
        <div className="orbit" />
        <i className="glint" /><i className="glint" />
        <Guide name="Nova" />
        <div className="example" aria-live="polite">
          <span>Nova</span>
          <p key={active}>{features[active].example}</p>
        </div>
      </div>
    </section>
  );
}

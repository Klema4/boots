"use client";

import { useRef, useState } from "react";
import Image from "next/image";
import { IconCheck, IconHeartFilled, IconPointerFilled, IconPlus } from "@tabler/icons-react";
import { gsap } from "gsap";
import { useMotion } from "./motionTools";
import { Guide } from "./Guide";

const features = [
  {
    title: "Personal memory",
    description: "Teach your bot the little details you’d like it to remember.",
    example: "You like short subject lines. How about “Fresh from the kiln”?",
    art: <span className="memo">
      <span className="memo-page"><i /><i /><i /></span>
      <IconHeartFilled />
    </span>,
  },
  {
    title: "Scheduled routines",
    description: "Pick a time for a recurring task and get the result in your chat.",
    example: "I’ll send you a draft of the studio newsletter every Friday at 8 AM.",
    art: <span className="datebook">
      <span className="calendar-leaf"><b>Friday</b>12</span>
      <span className="dial"><i /><i /></span>
    </span>,
  },
  {
    title: "Bot conversations",
    description: "Let your bots ask each other questions and read their replies.",
    example: "Scout checked the weather. Let’s move Saturday’s pottery class indoors.",
    art: <span className="exchange">
      <span><Image src="/ghost.webp" alt="" width={64} height={64} /><i /><i /><i /></span>
      <span><Image src="/flower.webp" alt="" width={64} height={64} /><i /><i /><i /></span>
    </span>,
  },
  {
    title: "A computer of their own",
    description: "Give a bot a Linux desktop. Watch it work or take control anytime.",
    example: "I opened the shop preview on my desktop. The new mugs are on the front page.",
    art: <span className="mini-screen">
      <span className="mini-sky"><i /></span>
      <IconPointerFilled />
    </span>,
  },
];

export function Features() {
  const [active, setActive] = useState<number | null>(null);
  const grid = useRef<HTMLDivElement>(null);
  useMotion(grid, () => {
    if (active === null) return;
    gsap.timeline({ defaults: { ease: "power2.out", duration: .27 } })
      .from(".skill[aria-pressed=true] .pick svg", { rotation: -30, scale: .9, transformOrigin: "center" })
      .from(".example p", { y: 5 }, 0);
  }, [active]);
  return (
    <section className="features" id="features" aria-labelledby="features-title">
      <div className="chapter-copy">
        <h2 id="features-title">Give each bot a job.</h2>
        <p>Pick a skill to see how Nova helps run a pottery studio.</p>
      </div>
      <div ref={grid} className="feature-grid">
        <div className="nova">
          <div className="orbit" /><div className="orbit" />
          <i className="glint" /><i className="glint" /><i className="glint" />
          <Guide name="Nova" />
          <div className="example" id="nova-example" aria-live="polite" aria-atomic="true">
            <span>Nova</span>
            <p>{features[active ?? 0].example}</p>
          </div>
        </div>
        {features.map(({ title, description, art, example }, index) => (
          <button type="button" className="skill" key={title} aria-label={title} aria-pressed={(active ?? 0) === index}
            aria-controls="nova-example" aria-describedby={`skill-${index}`} onClick={() => setActive(index)}>
            <span className="skill-copy">
              <strong>{title}</strong>
              <span id={`skill-${index}`}>{description}</span>
              <span className="pick" aria-hidden="true">{(active ?? 0) === index ? <IconCheck /> : <IconPlus />}</span>
            </span>
            <span className="skill-art" aria-hidden="true">{art}</span>
            <span className="inline-example" aria-hidden="true" data-expanded={active === index}>
              <span><b>Nova</b> {example}</span>
            </span>
          </button>
        ))}
      </div>
    </section>
  );
}

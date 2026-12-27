"use client";

import Link from "next/link";
import { ScrollTrigger } from "gsap/ScrollTrigger";
import { useRef } from "react";
import { IconArrowUp } from "@tabler/icons-react";
import { Wordmark } from "./Avatar";
import { reveal, useMotion } from "./motionTools";
import "./footer.css";

const github = "https://github.com/Klema4/boots";
const groups = {
  Product: [["Downloads", "/#downloads"], ["Features", "/#features"], ["Bot studio", "/studio/"], ["Connectors", "/connectors/"], ["FAQ", "/#faq"]],
  Guides: [["Run the server", "/docs/start/"], ["Pair devices", "/docs/devices/"], ["Bot computers", "/docs/computers/"], ["Set up routines", "/docs/routines/"], ["All docs", "/docs/"]],
  Project: [["GitHub", github], ["Releases", github + "/releases"], ["Apache 2.0", github + "/blob/main/LICENSE"]],
};

export function Footer() {
  const footer = useRef<HTMLElement>(null);
  useMotion(footer, (_, signal) => {
    // The persistent footer moves when filtering apps, opening a FAQ or changing routes.
    // A forced refresh resets scrollTop, cancelling native anchor scrolling.
    // GSAP's safe refresh batches size changes and waits for scrolling to end.
    const resize = new ResizeObserver(() => ScrollTrigger.refresh(true));
    resize.observe(document.body);
    signal.addEventListener("abort", () => resize.disconnect());
    reveal(".footer-directory")
      .from(".wordmark, .footer-directory h3", { y: 12, stagger: .07 })
      .from(".footer-directory-links a", { y: 7, duration: .72, stagger: .035 }, .15)
      .from(".to-top", { y: 7 }, .48);
    reveal(".horizon")
      .from(".horizon i", { scaleY: .06, transformOrigin: "bottom", duration: 1.9,
        stagger: { from: "center", each: .1 }, ease: "sine.out" })
      .from(".horizon .glint", { rotation: -65, scale: 0, stagger: .19 }, .65);
  });
  return (
    <footer ref={footer}>
      <div className="footer-directory">
        <Wordmark />
        {Object.entries(groups).map(([name, links]) => (
          <div className="footer-directory-links" key={name}>
            <h3>{name}</h3>
            {links.map(([label, url]) => <Link key={url} href={url}>{label}</Link>)}
          </div>
        ))}
        <a className="to-top" href="#top">Back to top <IconArrowUp size={16} /></a>
      </div>
      <div className="horizon" aria-hidden="true">
        {[34, 48, 65, 83, 100, 83, 65, 48, 34].map((height, i) => <i key={i} style={{height: height + "%"}} />)}
        <span className="glint" /><span className="glint" /><span className="glint" />
      </div>
    </footer>
  );
}

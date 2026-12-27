"use client";

import Link from "next/link";
import { useState } from "react";
import {
  IconApps, IconArrowRight, IconBrandChrome, IconDeviceDesktop, IconFileText,
  IconFolder, IconPointerFilled, IconTerminal2, IconWifiOff,
} from "@tabler/icons-react";
import { Avatar } from "./Avatar";
import "./computers.css";

const examples = [
  {
    name: "Nova", shape: "cat", color: "#ad83fe",
    caption: <>Nova previews the studio’s new mug collection in Chromium and saves the page to <code>/work/shop.html</code>.</>,
  },
  {
    name: "Byte", shape: "robot", color: "#59baff",
    caption: <>Byte runs a Python script to count this week’s orders and saves the packing list to <code>/work/packing.csv</code>.</>,
  },
];

function Shop() {
  return (
    <div className="guest-window guest-shop">
      <div className="guest-title"><IconBrandChrome />file:///work/shop.html</div>
      <div className="shop-page">
        <div><small>Clay Studio</small><strong>Fresh from<br />the kiln.</strong></div>
        <svg viewBox="0 0 160 148" fill="none">
          <ellipse cx="76" cy="130" rx="60" ry="7" fill="#ecbb86" />
          <g transform="rotate(8 78 78)">
            <path d="M109 51C161 33 162 106 108 101" stroke="#3158bb" strokeWidth="15" />
            <path d="M16 33H124L120 102Q118 127 71 127Q20 127 19 102Z" fill="#507be1" />
            <ellipse cx="70" cy="33" rx="54" ry="14" fill="#a2c2ff" />
            <ellipse cx="70" cy="33" rx="46" ry="9" fill="#25489c" />
            <path d="M18 72Q35 91 45 77T70 80T98 82T122 76" stroke="#fff4d8" strokeWidth="10" />
          </g>
        </svg>
      </div>
    </div>
  );
}

function Orders() {
  return (
    <div className="guest-window guest-orders">
      <div className="guest-title"><IconTerminal2 />Terminal · /work</div>
      <pre><b>$</b> python3 orders.py{"\n"}12 mugs · 6 bowls · 3 vases{"\n\n"}<b>✓</b> Saved packing.csv</pre>
    </div>
  );
}

export function Computers() {
  const [selected, setSelected] = useState(0);
  const example = examples[selected];
  return (
    <section className="computers" id="computers" aria-labelledby="computers-title">
      <div className="chapter-copy">
        <h2 id="computers-title">A computer for every bot.</h2>
        <p>Each private bot can have its own Linux desktop and files. One host can run a separate virtual machine (VM) or Docker container for each bot.</p>
        <div className="computer-tip">
          <IconTerminal2 aria-hidden />
          <div><h3>Give it a task in chat.</h3>
            <p>Ask your bot to run Python or build a web page. Files it saves in <code>/work</code> are there when it wakes up.</p></div>
        </div>
        <div className="computer-tip">
          <IconDeviceDesktop aria-hidden />
          <div><h3>Watch or take over.</h3>
            <p>See the desktop live. Take control to pause new bot actions and use the mouse and keyboard yourself.</p></div>
        </div>
        <Link className="button" href="/docs/computers/">Set up bot computers <IconArrowRight size={19} /></Link>
      </div>
      <figure className="computer-demo">
        <div className="computer-picker" role="group" aria-label="Example desktops">
          {examples.map(({ name, shape, color }, index) =>
            <button type="button" key={name} aria-pressed={selected === index} aria-controls="computer-example"
              onClick={() => setSelected(index)}>
              <Avatar shape={shape} color={color} tilted />{name}
            </button>
          )}
        </div>
        <div key={example.name} className="computer-screen" aria-hidden="true">
          <div className="computer-bar"><IconApps />{example.name}’s computer <IconWifiOff />Offline</div>
          {selected === 0 ? <Shop /> : <Orders />}
          <div className="computer-pointer"><IconPointerFilled />{example.name}</div>
          <div className="computer-dock"><IconBrandChrome /><IconFolder /><IconFileText /><IconTerminal2 /></div>
        </div>
        <figcaption id="computer-example" aria-live="polite" aria-atomic="true">{example.caption}</figcaption>
      </figure>
    </section>
  );
}

"use client";

import { useRef, useState } from "react";
import { IconChevronLeft, IconChevronRight, IconPlayerPauseFilled, IconPlayerPlayFilled } from "@tabler/icons-react";
import { useMotion } from "./motionTools";
import "./hosts.css";

function Board() {
  return (
    <svg viewBox="0 0 220 165">
      <defs>
        <linearGradient id="pcb" x2="1" y2="1">
          <stop stopColor="#92ffbb"/><stop offset="1" stopColor="#00a98d"/>
        </linearGradient>
      </defs>
      <g transform="translate(12 89) matrix(.9 -.47 .9 .47 0 0)">
        <rect y="6" x="-6" width="128" height="90" rx="8" fill="#087360"/>
        <rect width="128" height="90" rx="8" fill="url(#pcb)" stroke="#98ffd2" strokeWidth="1.5"/>
        <g fill="none" stroke="#048665" strokeWidth="1.2">
          {[0, 4, 8, 12, 16, 20].map(n => <path key={n} d={`M12 ${40+n}h16l10 -10h42l18 18h20`} />)}
          <path d="M66 4v56l14 14h25M72 4v52l14 14h20"/>
        </g>
        {[[8,8],[8,82],[120,8],[120,82]].map(([x,y]) =>
          <circle key={x+y} cx={x} cy={y} r="4" fill="#16383c" stroke="#fee496" strokeWidth="2"/>)}
        <rect x="18" y="6" width="82" height="10" rx="2" fill="#25364b" />
        {Array.from({ length: 16 }, (_, i) =>
          <path key={i} d={`M${21+i*5} 12l5 -5`} stroke="#ffdc72" strokeWidth="2.6" strokeLinecap="round" />)}
        <rect x="37" y="26" width="36" height="36" rx="4" fill="#0b2836" />
        <rect x="41" y="22" width="36" height="36" rx="4" fill="#304458" stroke="#192635" />
        <rect x="46" y="27" width="26" height="26" rx="3" fill="#bdcde2"/>
        <path d="M55 35v10m8 -10v10" stroke="#445165" strokeWidth="4" strokeLinecap="round"/>
        <path d="M18 26h11v33H18zM44 69h28v8H44zM80 20h10v23H80z" fill="#243746"/>
        <circle cx="18" cy="72" r="3" fill="#eaff71" />
      </g>
      {[0, 1, 2].map(i => <g key={i} transform={`translate(${96+i*24} ${116-i*12.5})`}>
        <path d="M0 0v-24l24 -13 21 11v24L21 11Z" fill="#95a7be" />
        <path d="M0 -24l24 -13 21 11-24 13Z" fill="#edf4ff"/>
        <path d="M21 -13l24 -13v24L21 11Z" fill="#c6d9eb"/>
        <g transform="matrix(1 -.54 0 1 24 -11)">
          <rect width="18" height="17" rx="1" fill="#1e2539"/>
          {i === 0 ? <path d="M3 3h12v8h-3v3H6v-3H3z" fill="#485774"/> :
            <path d="M2 5h14M2 12h14" stroke="#4aacff" strokeWidth="3" />}
        </g>
      </g>)}
      <g transform="matrix(1 .52 0 1 32 91)">
        <rect width="22" height="13" rx="3" fill="#c4d1e4"/>
        <rect x="3" y="3" width="16" height="7" rx="3.5" fill="#182137" />
        <rect x="29" width="18" height="13" rx="2" fill="#c4d1e4"/>
        <rect x="32" y="3" width="12" height="7" rx="2" fill="#182137" />
      </g>
    </svg>
  );
}

function Mini() {
  return (
    <svg viewBox="0 0 220 165">
      <defs>
        <linearGradient id="alu">
          <stop stopColor="#c5cee0"/><stop offset=".44" stopColor="#f1f4ff"/>
          <stop offset=".59" stopColor="#a4aec5"/><stop offset="1" stopColor="#808fa7"/>
        </linearGradient>
        <linearGradient id="lid" x2=".8" y2=".8">
          <stop stopColor="#fff"/><stop offset="1" stopColor="#c6cee0"/>
        </linearGradient>
      </defs>
      <ellipse cx="110" cy="113" rx="70" ry="31" fill="#0e1420"/>
      <path d="M16 60v34q0 8 13 14l70 31q17 7 32 0l62 -32q11 -6 11 -14V60Z" fill="url(#alu)"/>
      <path d="M28 49 90 19q15 -7 32 0l70 30q24 11 0 23l-62 31q-15 7-31 0L28 72q-24 -11 0 -23Z" fill="url(#lid)" stroke="#edf4ff" strokeWidth="1.4"/>
      <g transform="translate(110 61) scale(1 .54) rotate(-32)">
        <path d="M-23 0 -12 -21H12L23 0 12 21H-12Z" stroke="#8794ab" strokeWidth="6" strokeLinejoin="round" fill="#8794ab"/>
        <path d="M-6 -5v10M6 -5v10" stroke="#e0e7f2" strokeWidth="7" strokeLinecap="round" />
      </g>
      <g transform="matrix(1 .45 0 1 36 96)" fill="#23273a">
        <rect y="-5" width="14" height="5" rx="2.5"/><rect x="19" y="-5" width="14" height="5" rx="2.5"/>
        <circle cx="53" cy="-2" r="3"/>
      </g>
      <circle cx="180" cy="96" r="2" fill="#fff"/>
    </svg>
  );
}

function Rack() {
  return (
    <svg viewBox="0 0 220 165">
      <defs>
        <linearGradient id="metal" x2="1" y2="1">
          <stop stopColor="#a19bd4"/><stop offset="1" stopColor="#646dae"/>
        </linearGradient>
      </defs>
      {[2, 1, 0].map(n => <g key={n} transform={`translate(0 ${n*25})`}>
        <path d="M21 45 100 8q6 -3 13 0l86 34v23l-82 38q-5 2-11 0L21 68Z" fill="#434b7d"/>
        <path d="M21 45 100 8q6 -3 13 0l86 34-82 38q-5 2-11 0Z" fill="url(#metal)"/>
        <path d="M21 45l86 35v23L21 68Z" fill="#242a4a"/>
        <g transform="matrix(1 .405 0 1 26 51)">
          <rect width="76" height="15" rx="3" fill="#141b36" />
          <path d="M6 4v7m5 -7v7m5 -7v7m5 -7v7m5 -7v7m5 -7v7m5 -7v7m5 -7v7m5 -7v7" stroke="#555d85" strokeWidth="2"/>
          <circle cx="62" cy="7.5" r="2.5" fill="#ffc16d"/><circle cx="70" cy="7.5" r="2.5" fill="#6fffd1"/>
        </g>
        <path d="M126 87 189 58" stroke="#616a9a" strokeWidth="3" strokeLinecap="round"/>
      </g>)}
      <path transform="translate(110 43) scale(1 .52) rotate(23)" fill="#f3f5ff" d="M-18 15a13 13 0 0 1 -2 -26 18 18 0 0 1 34 -2 14 14 0 1 1 4 28Z"/>
    </svg>
  );
}

const hosts = [{ name: "Pi board", Art: Board }, { name: "Mac mini", Art: Mini }, { name: "VPS", Art: Rack }];

export function HostModels() {
  const root = useRef<HTMLDivElement>(null);
  const [index, setIndex] = useState(0);
  const [paused, setPaused] = useState(false);

  useMotion(root, (element, signal) => {
    if (paused) return;
    let timer: number | undefined;
    const observer = new IntersectionObserver(([entry]) => {
      clearInterval(timer);
      if (entry.isIntersecting && entry.intersectionRatio >= .5) {
        timer = window.setInterval(() => setIndex(i => (i + 1) % hosts.length), 5600);
      }
    }, { threshold: .5 });
    observer.observe(element);
    signal.addEventListener("abort", () => { observer.disconnect(); clearInterval(timer); });
  }, [paused]);

  function select(offset: number) {
    setPaused(true);
    setIndex(i => (i + hosts.length + offset) % hosts.length);
  }

  return (
    <div className="hosts" ref={root} role="group" aria-label="Hosting examples">
      <div className="machines" aria-hidden="true">
        {hosts.map(({ name, Art }, i) => <div key={name} data-active={index === i}><Art /></div>)}
      </div>
      <div className="host-controls">
        <button aria-label="Previous host" onClick={() => select(-1)}><IconChevronLeft /></button>
        <span aria-live={paused ? "polite" : "off"}>{hosts[index].name}</span>
        <button aria-label="Next host" onClick={() => select(1)}><IconChevronRight /></button>
        <button aria-label={paused ? "Play hosts" : "Pause hosts"} className="host-toggle" onClick={() => setPaused(!paused)}>
          {paused ? <IconPlayerPlayFilled /> : <IconPlayerPauseFilled />}
        </button>
      </div>
    </div>
  );
}

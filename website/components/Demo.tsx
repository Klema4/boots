"use client";

import { type CSSProperties, useEffect, useLayoutEffect, useRef, useState } from "react";
import { IconArrowUp, IconBrain, IconClock, IconLayoutSidebarRight,
  IconMessage, IconPlayerPause, IconPlayerPlay, IconRefresh, IconSearch, IconX,
  IconPointer, IconChevronRight } from "@tabler/icons-react";
import { gsap } from "gsap";
import { useMotion } from "./motionTools";
import { Avatar } from "./Avatar";
import { crew } from "./crew";
import "./demo.css";

export function Demo() {
  const [selected, setSelected] = useState(0);
  const [topic, setTopic] = useState(0);
  const [sent, setSent] = useState(false);
  const [typing, setTyping] = useState(false);
  const slide = useRef<gsap.core.Timeline | null>(null);
  const [library, setLibrary] = useState(false);
  const [side, setSide] = useState(true);
  const [filter, setFilter] = useState<string | null>(null);
  const [paused, setPaused] = useState<string[]>([]);
  const workspace = useRef<HTMLDivElement>(null);
  const thread = useRef<HTMLDivElement>(null);
  const bot = crew[selected];
  const chat = bot.chats[topic];
  const stopped = paused.includes(bot.name);

  function choose(index: number, chat = 0) {
    setSelected(index);
    setTopic(chat);
    setSent(false);
    setTyping(false);
    setFilter(null);
  }

  function send() {
    setTyping(!sent && !window.matchMedia("(prefers-reduced-motion: reduce)").matches);
    setSent(!sent);
  }

  useEffect(() => {
    if (!typing) return;
    const timer = setTimeout(() => setTyping(false), 960);
    return () => clearTimeout(timer);
  }, [typing]);

  useLayoutEffect(() => {
    const pane = thread.current!;
    const smooth = sent && !window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    pane.scrollTo({ top: sent ? pane.scrollHeight : 0, behavior: smooth ? "smooth" : "instant" });
  }, [sent, selected, topic, typing]);

  useMotion(thread, pane => {
    const chat = gsap.timeline({ defaults: { ease: "back.out(1.65)", duration: .98 } });
    if (sent) {
      chat.from(".follow-up.question", { y: 22, scale: .86, transformOrigin: "right bottom" });
    } else {
      chat.from(".question", { y: 16, scale: .92, transformOrigin: "right bottom" })
        .from(".reply", { y: 19, scale: .92, transformOrigin: "left bottom" }, .2);
      if (pane.querySelector(".schedule")) {
        chat.from(".schedule li", { x: -9, stagger: .13 }, .43);
      }
    }
  }, [sent, selected, topic]);

  useMotion(thread, () => {
    if (!sent) return;
    if (typing) {
      gsap.to(".typing i", { y: -5, stagger: .13, duration: .28, repeat: 1, yoyo: true, ease: "sine.inOut" });
    } else {
      gsap.from(".follow-up.reply", { y: 17, scale: .83, transformOrigin: "left bottom",
        duration: 1.14, ease: "elastic.out(1,.72)" });
    }
  }, [sent, typing]);

  useMotion(workspace, (pane, signal) => {
    // Animate the conversation width but keep the sidebar at its natural
    // width so the text doesn't wrap while the panel slides out of view.
    const panel = gsap.timeline({ paused: true })
      .fromTo(pane, { "--side-width": "0%" }, { "--side-width": "23%", duration: .74, ease: "power2.inOut" })
      .fromTo(".details", { x: 28 }, { x: 0, duration: .74, ease: "back.out(2)" }, 0)
      .fromTo(".chat-head .tool svg", { rotationY: 180 }, { rotationY: 0, duration: .74, ease: "sine.inOut" }, 0);
    slide.current = panel.progress(pane.classList.contains("wide") ? 0 : 1);
    signal.addEventListener("abort", () => { slide.current = null; });
  });
  useMotion(workspace, () => {
    gsap.timeline({ defaults: { ease: "back.out(1.45)", duration: .94 } })
      .from(".memory-note, .thread-link", { x: 16, scale: .96, stagger: .12 })
      .from(".routine", { y: 9 }, .16);
  }, [library, selected]);
  useMotion(workspace, () => {
    gsap.from(".composer svg", { rotation: -42, scale: .68, transformOrigin: "center",
      duration: .92, ease: "elastic.out(1,.7)" });
  }, [sent]);

  return (
    <section id="demo" aria-label="Interactive Boots demo" aria-describedby="hint">
      <div ref={workspace} className={side ? "window" : "window wide"} style={{ "--accent": bot.color } as CSSProperties}>
        <div className="workspace">
          <div className="toolbar">
            <span className="lights"><i /><i /><i /></span>
            <button type="button" className="tool" aria-label={filter === null ? "Find a bot" : "Close search"}
              onClick={() => setFilter(filter === null ? "" : null)}>
              {filter === null ? <IconSearch /> : <IconX />}
            </button>
          </div>
          <div className="pinned">
            {crew.map((member, index) => (
              <button key={member.name} aria-pressed={index === selected} onClick={() => choose(index)}>
                <Avatar {...member} />{member.name}
              </button>
            ))}
          </div>
          <div className="roster">
            {filter === null ? <p>Workspace</p> :
              <input type="search" autoFocus aria-label="Search bots" placeholder="Search bots"
                value={filter} onChange={event => setFilter(event.target.value)}
                onKeyDown={event => { if (event.key === "Escape") setFilter(null); }} />}
            {crew.map((member, index) => member.name.toLowerCase().includes(filter?.toLowerCase() || "") && (
              <button key={member.name} onClick={() => choose(index)} aria-pressed={selected === index}>
                <Avatar {...member} tilted />
                <span>{member.name}<small>{member.chats[0].answer}</small></span>
              </button>
            ))}
            <span className="nothing">No bots found</span>
          </div>
        </div>

        <div className="conversation">
          <div className="chat-head">
            <span><Avatar {...bot} />{bot.name}</span>
            <button className="tool" aria-label="Chat details" aria-expanded={side} aria-controls="chat-details"
              onClick={() => {
                if (side) slide.current?.reverse();
                else slide.current?.play();
                setSide(!side);
              }}>
              <IconLayoutSidebarRight />
            </button>
          </div>
          <div className="thread" ref={thread} aria-live="polite">
            <div className="bubble question">{chat.prompt}</div>
            <div className="bubble reply">{chat.answer}
              {chat.events && <ul className="schedule">
                {chat.events.map(([time, event]) => <li key={time}><span>{time}</span>{event}</li>)}
              </ul>}
            </div>
            {sent && <>
              <div className="bubble question follow-up">{chat.next}</div>
              {typing ? <div className="bubble typing" role="status" aria-label={bot.name + " is typing"}>
                <i /><i /><i />
              </div> : <div className="bubble reply follow-up">{chat.reply}</div>}
            </>}
          </div>
          <button className="composer" onClick={send}>
            {sent ? "Replay this chat" : chat.next}
            <span>{sent ? <IconRefresh size={18} /> : <IconArrowUp size={19} />}</span>
          </button>
          <button className="mobile-topic" onClick={() => choose(selected, 1 - topic)}>
            {bot.chats[1 - topic].title} <IconChevronRight size={15} />
          </button>
        </div>

        <div className="details" id="chat-details" inert={!side}>
          <div className="demo-tabs">
            <button aria-pressed={!library} onClick={() => setLibrary(false)}>Chats</button>
            <button aria-pressed={library} onClick={() => setLibrary(true)}>Library</button>
          </div>
          {library ? (
            <div className="memory-note"><IconBrain /> <strong>Memory</strong><p>{bot.memory}</p></div>
          ) : bot.chats.map((option, index) => (
            <button className="thread-link" aria-pressed={index === topic}
              onClick={() => choose(selected, index)} key={option.title}>
              <IconMessage size={18} />
              <span>{option.title}<small>{index === topic && sent ? 4 : 2} messages</small></span>
            </button>
          ))}
          <p>Routines</p>
          <button className="routine" onClick={() => setPaused(stopped ?
            paused.filter(name => name !== bot.name) : [...paused, bot.name])}
            aria-label={(stopped ? "Resume " : "Pause ") + bot.routine}>
            <IconClock size={17} />
            <span>{bot.routine}<small>{stopped ? "Paused" : bot.time}</small></span>
            {stopped ? <IconPlayerPlay size={15} /> : <IconPlayerPause size={15} />}
          </button>
        </div>
      </div>
      <p className="hint" id="hint"><IconPointer size={18} /> Pick a bot and send a suggested message to try a sample chat.</p>
    </section>
  );
}

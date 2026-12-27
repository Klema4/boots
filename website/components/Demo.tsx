"use client";

import { type CSSProperties, useLayoutEffect, useRef, useState } from "react";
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
    setFilter(null);
  }

  useLayoutEffect(() => {
    const pane = thread.current!;
    pane.scrollTop = sent ? pane.scrollHeight : 0;
  }, [sent, selected, topic]);

  useMotion(thread, pane => {
    const chat = gsap.timeline({ defaults: { ease: "power2.out" } })
      .from(sent ? ".follow-up" : ".bubble", { y: 8, scale: .984, duration: .94, stagger: .28 });
    if (!sent && pane.querySelector(".schedule")) {
      chat.from(".schedule li", { x: -6, duration: .86, stagger: .15 }, .45);
    }
  }, [sent, selected, topic]);

  useMotion(workspace, () => {
    if (!side) return;
    gsap.timeline({ defaults: { ease: "power2.out", duration: 1.05 } })
      .from(".demo-tabs button, .details > p, .routine", { y: 5, stagger: .13 })
      .from(".memory-note, .thread-link", { x: 6, stagger: .18 }, .14);
  }, [side, library, selected]);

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
            <button className="tool" aria-label="Chat details" aria-expanded={side} onClick={() => setSide(!side)}>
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
              <div className="bubble reply follow-up">{chat.reply}</div>
            </>}
          </div>
          <button className="composer" onClick={() => setSent(!sent)}>
            {sent ? "Replay this chat" : chat.next}
            <span>{sent ? <IconRefresh size={18} /> : <IconArrowUp size={19} />}</span>
          </button>
          <button className="mobile-topic" onClick={() => choose(selected, 1 - topic)}>
            {bot.chats[1 - topic].title} <IconChevronRight size={15} />
          </button>
        </div>

        {side && <div className="details">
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
        </div>}
      </div>
      <p className="hint" id="hint"><IconPointer size={18} /> Pick a bot and send a suggested message to try a sample chat.</p>
    </section>
  );
}

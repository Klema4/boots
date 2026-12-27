import Link from "next/link";
import { IconArrowRight, IconBrandDiscordFilled, IconClock, IconWifi, IconBattery4, IconAntennaBars5, IconPlus, IconArrowUp } from "@tabler/icons-react";
import { Avatar } from "./Avatar";

const lineup = [
  ["cloud", "#74c0ff", "sleepy"], ["bear", "#ff9348", "grin"], ["heart", "#ff71a2", "kitty"],
  ["bunny", "#aa84ff", "classic"], ["scallop", "#ffd75b", "laugh"], ["mushroom", "#ff5260", "wow"], ["robot", "#7fe5bd", "classic"],
];

export function StudioIntro() {
  return (
    <section className="studio-intro">
      <div className="lineup">
        {lineup.map(([shape, color, expression]) =>
          <button key={shape} type="button" data-member={shape} aria-label={`Animate the ${shape}`} disabled>
            <span className="chorus">
              <span className="performer"><Avatar shape={shape} color={color} expression={expression} /></span>
            </span>
          </button>
        )}
      </div>
      <h2>Make one of your own.</h2>
      <p>Pick a shape, a face and a color. Take your bot home as an SVG.</p>
      <Link href="/studio/" className="button">Open bot studio <IconArrowRight size={20} /></Link>
    </section>
  );
}

export function Devices() {
  return (
    <section className="night">
      <div className="chapter">
        <div className="chapter-copy">
          <h2>Take your bots<br /> with you.</h2>
          <p>Start a chat on your computer, pick it up on your phone or ask your bot from Discord. Your server keeps the conversation together.</p>
          <Link className="button light" href="/docs/devices/">Connect a device <IconArrowRight size={20} /></Link>
        </div>
        <div className="devices" aria-label="Example of a reminder on mobile and Discord">
          <i className="glint" /><i className="glint" />
          <div className="phone">
            <div className="status-bar">9:41 <span /><IconAntennaBars5 size={18}/><IconWifi size={16}/><IconBattery4 size={18}/></div>
            <div className="phone-name"><Avatar shape="ghost" color="#ff758c" />Scout</div>
            <p className="ask">Remind me to grab a picnic on the way to the lake.</p>
            <p>I’ll remind you before the train leaves tomorrow.</p>
            <small><IconClock size={14} /> 7:00 AM · Saturday</small>
            <p>Time to grab a picnic! The bakery by the station is open.</p>
            <div className="message"><IconPlus size={19} /> Message Scout <IconArrowUp size={18} /></div>
          </div>
          <div className="discord">
            <IconBrandDiscordFilled size={29} />
            <span>Scout <small>Discord</small><p>Time to grab a picnic!</p></span>
          </div>
        </div>
      </div>
    </section>
  );
}

export function Hosting() {
  return (
    <section className="chapter hosting">
      <div className="server-art" aria-hidden="true">
        <div className="server-stack">
          <div className="unit" /><div className="unit" />
          <div className="unit"><Avatar shape="hexagon" tilted color="#ff941c" /></div>
        </div>
      </div>
      <div className="chapter-copy">
        <h2>Host it at home.</h2>
        <p>Boots runs on a VPS, a home server or even a Raspberry Pi. The server itself uses about 10 MB of memory. Your chosen model provider handles the replies.</p>
        <Link className="button" href="/docs/models/">Explore model options <IconArrowRight size={20} /></Link>
      </div>
    </section>
  );
}

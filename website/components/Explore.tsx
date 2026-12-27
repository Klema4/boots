import Link from "next/link";
import { IconArrowRight, IconArrowUpRight, IconBrandGithubFilled, IconBrandDiscordFilled, IconClock, IconWifi, IconBattery4, IconAntennaBars5, IconPlus, IconArrowUp } from "@tabler/icons-react";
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

export function Hosting() {
  return (
    <section className="night" aria-labelledby="hosting-title">
      <div className="chapter-copy">
        <h2 id="hosting-title">Your crew, anywhere.</h2>
        <p>Run Boots on your server and take the conversation with you.</p>
      </div>
      <div className="night-grid">
        <div className="mobile-card">
          <div className="night-copy">
            <h3>One chat across devices.</h3>
            <p>Start on your desktop and pick up where you left off on your phone or in Discord.</p>
            <Link href="/docs/devices/">Connect a device <IconArrowRight size={18}/></Link>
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
        <div className="host-card">
          <div className="night-copy">
            <h3>Host it at home.</h3>
            <p>A Raspberry Pi, a home server or a VPS can run Boots. Your model provider handles the replies.</p>
            <Link href="/docs/models/">Choose a model <IconArrowRight size={18}/></Link>
          </div>
          <div className="server-art" aria-hidden="true">
            <div className="server-stack">
              <div className="unit" /><div className="unit" />
              <div className="unit"><Avatar shape="hexagon" tilted color="#ff941c" /></div>
            </div>
          </div>
        </div>
        <div className="ram-card">
          <h3>~10 MB</h3>
          <p>Server memory usage</p>
          <div className="meter" aria-hidden="true">
            {Array.from({ length: 28 }, (_, i) => <i key={i} style={{height: 16 + 84 * (i / 27) ** 2 + "%"}} />)}
          </div>
        </div>
        <a className="source-card" href="https://github.com/Klema4/boots">
          <IconBrandGithubFilled size={43}/><IconArrowUpRight size={24}/>
          <h3>Open source.</h3>
          <p>Apache 2.0 license</p>
        </a>
      </div>
    </section>
  );
}

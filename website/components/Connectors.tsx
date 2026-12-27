import Link from "next/link";
import Image from "next/image";
import { IconArrowRight } from "@tabler/icons-react";
import calendar from "../../mobile/assets/connectors/google_calendar.png";
import figma from "../../mobile/assets/connectors/figma.png";
import spotify from "../../mobile/assets/connectors/spotify.png";
import slack from "../../mobile/assets/connectors/slack.png";
import discord from "../../mobile/assets/connectors/discord.png";
import drive from "../../mobile/assets/connectors/google_drive.png";
import gmail from "../../mobile/assets/connectors/google_gmail.png";
import notion from "../../mobile/assets/connectors/notion.png";

import { Guide } from "./Guide";

const logos = { "Google Calendar": calendar, Figma: figma, Spotify: spotify, Slack: slack,
  Discord: discord, "Google Drive": drive, Gmail: gmail, Notion: notion };

export function Connectors() {
  return (
    <section className="chapter connectors" id="connectors">
      <div className="stage sprout">
        <div className="orbit" /><div className="orbit" />
        <Guide name="Sprout" />
        {Object.entries(logos).map(([name, icon], index) => {
          const angle = index * Math.PI / 4;
          return (
            <Link key={name} href={"/connectors/?q=" + encodeURIComponent(name)} title={name} className="satellite"
              style={{ left: 50 + 38 * Math.cos(angle) + "%", top: 50 + 38 * Math.sin(angle) + "%" }}>
              <Image src={icon} width={40} height={40} alt={name} />
            </Link>
          );
        })}
      </div>
      <div className="chapter-copy">
        <h2>350+ connectors.</h2>
        <p>Let Sprout check your calendar, plan dinner for a busy night and add groceries to Todoist. New connections start with read access. You decide when a bot can make changes.</p>
        <Link className="button" href="/connectors/">Browse connectors <IconArrowRight size={19} /></Link>
      </div>
    </section>
  );
}

import Link from "next/link";
import Image from "next/image";
import { IconArrowRight } from "@tabler/icons-react";
import { Guide } from "./Guide";
import catalog from "./catalog.json";

const logos = [
  "google_gmail", "notion", "slack", "figma", "google_calendar", "github",
  "spotify", "google_drive", "discord", "trello", "dropbox", "youtube",
  "todoist", "airtable", "stripe", "asana", "linear", "telegram",
];

export function Connectors() {
  return (
    <section className="connectors" id="connectors" aria-labelledby="apps-title">
      <div className="chapter-copy">
        <h2 id="apps-title">{catalog.length} connectors.</h2>
        <p>Give Sprout access to your apps. New connections start with read access, and you decide what your bot can change.</p>
        <Link className="button" href="/connectors/">Browse connectors <IconArrowRight size={19} /></Link>
      </div>
      <div className="sprout">
        <div className="app-hub">
          <div className="orbit" />
          <i className="glint" /><i className="glint" />
          <Guide name="Sprout" />
        </div>
        {logos.map(logo => {
          const [name] = catalog.find(row => row[4] === logo)!;
          return (
            <Link key={logo} className="satellite" href={{ pathname: "/connectors/", query: { q: name } }}
              title={name} prefetch={false}>
              <Image src={`/connectors/${logo}.png`} width={56} height={56} alt={name} />
            </Link>
          );
        })}
      </div>
    </section>
  );
}

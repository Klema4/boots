import { IconArrowUpRight, IconDownload } from "@tabler/icons-react";
import { apps, repo, server } from "./releases";
import "./downloads.css";

const cards = [...apps, server];

export function Downloads() {
  return (
    <section className="downloads" id="downloads" aria-labelledby="downloads-title">
      <h2 id="downloads-title">Download Boots.</h2>
      <p><a href="#start">Install the server in one line</a>, then pair your phone or computer.</p>
      <div className="download-grid">
        {cards.map(({ name, icon: Icon, description, files }) => (
          <article key={name}>
            <Icon size={38} stroke={1.8} aria-hidden />
            <h3>{name}</h3>
            <p>{description}</p>
            <div className="download-files">
              {files.map(([label, file]) => (
                <a className="button" key={file} href={`${repo}/releases/latest/download/${file}`}
                  aria-label={`Download Boots for ${name} (${label})`}>
                  <IconDownload size={17} aria-hidden />{label}
                </a>
              ))}
            </div>
            <a className="download-guide" href={name === "Server" ? "/docs/start/" : `${repo}/blob/main/docs/apps.md#${name.toLowerCase()}`}>
              {name} setup <IconArrowUpRight size={16} aria-hidden />
            </a>
          </article>
        ))}
      </div>
    </section>
  );
}

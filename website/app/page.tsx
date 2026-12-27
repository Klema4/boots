import { IconArrowRight, IconPlayerPlayFilled } from "@tabler/icons-react";
import { Header } from "../components/Header";
import { Sky } from "../components/Sky";
import { Demo } from "../components/Demo";
import { Features } from "../components/Features";
import { Connectors } from "../components/Connectors";
import { Downloads } from "../components/Downloads";
import { Faq } from "../components/Faq";
import { Start } from "../components/Start";
import { Hosting, StudioIntro } from "../components/Explore";
import { Motion } from "../components/Motion";
import { pageMetadata } from "./metadata";
import "../components/bento.css";

export const metadata = pageMetadata(
  "/",
  "Boots — Your own AI crew",
  "Run your own AI bots with memory, tools and scheduled routines. Chat on desktop, mobile or Discord. Boots is free and open source.",
);

export default function Home() {
  return (
    <Motion>
      <main id="top">
        <div className="opening">
          <Header />
          <section className="hero">
            <Sky />
            <h1><span className="headline-line"><span>Your</span>{" "}<span>own</span></span>{" "}
              <span className="headline-line"><span>AI</span>{" "}<span>crew.</span></span></h1>
            <p>Build AI bots with their own memory, tools, and routines.{" "}<br />
              Run them on your server. Chat from any device.</p>
            <div className="hero-actions">
              <a className="button" href="#start">Get started <IconArrowRight size={21} /></a>
              <a className="button light" href="#demo"><IconPlayerPlayFilled size={17} /> Try the demo</a>
            </div>
          </section>
          <Demo />
        </div>
        <Features />
        <StudioIntro />
        <Connectors />
        <Hosting />
        <Downloads />
        <Faq />
        <Start />
      </main>
    </Motion>
  );
}

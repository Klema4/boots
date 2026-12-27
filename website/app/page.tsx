import { IconArrowRight, IconPlayerPlayFilled } from "@tabler/icons-react";
import { Header } from "../components/Header";
import { Sky } from "../components/Sky";
import { Demo } from "../components/Demo";
import { Features } from "../components/Features";
import { Computers } from "../components/Computers";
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
  "Give each AI bot its own memory, tools, routines and Linux computer. Run Boots on your server and chat on desktop, mobile or Discord.",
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
            <p>Give your bots memory, tools and a computer of their own.{" "}<br />
              Run Boots on your server. Chat from any device.</p>
            <div className="hero-actions">
              <a className="button" href="#start">Install in one line <IconArrowRight size={21} /></a>
              <a className="button light" href="#demo"><IconPlayerPlayFilled size={17} /> Try the demo</a>
            </div>
          </section>
          <Demo />
        </div>
        <Features />
        <Computers />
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

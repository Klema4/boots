import { IconArrowRight, IconPlayerPlayFilled } from "@tabler/icons-react";
import { Header } from "../components/Header";
import { Sky } from "../components/Sky";
import { Demo } from "../components/Demo";
import { Features } from "../components/Features";
import { Connectors } from "../components/Connectors";
import { Faq } from "../components/Faq";
import { Start } from "../components/Start";
import { Hosting, Devices, StudioIntro } from "../components/Explore";
import { Motion } from "../components/Motion";

export default function Home() {
  return (
    <Motion>
      <main id="top">
        <div className="opening">
          <Header />
          <section className="hero">
            <Sky />
            <h1>Your own <span>AI crew.</span></h1>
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
        <Devices />
        <Hosting />
        <Faq />
        <Start />
      </main>
    </Motion>
  );
}

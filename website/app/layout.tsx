import type { Metadata } from "next";
import localFont from "next/font/local";
import { Footer } from "../components/Footer";
import "./globals.css";
import "./chapters.css";

const body = localFont({
  src: "../../companion/crates/boots-gpui/assets/InstrumentSans.ttf",
  weight: "400 700",
  variable: "--instrument",
});

const display = localFont({
  src: "../../mobile/assets/fonts/GoogleSansFlexRounded-SemiBold.ttf",
  weight: "600",
  variable: "--rounded",
});

export const metadata: Metadata = {
  metadataBase: new URL("https://useboots.com"),
};

export default function Layout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" data-scroll-behavior="smooth" className={body.variable + " " + display.variable}>
      <body>{children}<Footer /></body>
    </html>
  );
}

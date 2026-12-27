"use client";

import Link from "next/link";
import { useState } from "react";
import { IconDownload, IconMenu2, IconX } from "@tabler/icons-react";
import { Wordmark } from "./Avatar";

export function Header() {
  const [open, setOpen] = useState(false);
  return (
    <header onKeyDown={event => {
      if (event.key === "Escape") {
        setOpen(false);
        event.currentTarget.querySelector("button")?.focus();
      }
    }} onBlur={event => {
      if (!event.currentTarget.contains(event.relatedTarget)) setOpen(false);
    }}>
      <Wordmark />
      <button className="menu-toggle" onClick={() => setOpen(!open)} aria-expanded={open}
        aria-controls="navigation" aria-label={open ? "Close menu" : "Open menu"}>
        {open ? <IconX /> : <IconMenu2 />}
      </button>
      <nav id="navigation" className={open ? "open" : ""} onClick={() => setOpen(false)}>
        <Link href="/#features">Features</Link>
        <Link href="/#computers">Computers</Link>
        <Link href="/studio/">Bot studio</Link>
        <Link href="/connectors/">Connectors</Link>
        <Link href="/#faq">FAQ</Link>
        <Link href="/docs/">Docs</Link>
        <a href="https://github.com/Klema4/boots">GitHub</a>
      </nav>
      <Link className="button header-download" href="/#downloads">
        <IconDownload size={20} /> Download
      </Link>
    </header>
  );
}

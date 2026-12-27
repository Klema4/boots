import Link from "next/link";
import { Wordmark } from "./Avatar";
import { IconArrowUp } from "@tabler/icons-react";

export function Footer() {
  return (
    <footer>
      <Wordmark />
      <div>
        <Link href="/studio/">Bot studio</Link>
        <Link href="/connectors/">Connectors</Link>
        <Link href="/docs/">Docs</Link>
        <a href="https://github.com/Klema4/boots">GitHub</a>
        <a href="https://github.com/Klema4/boots/blob/main/LICENSE">Apache 2.0</a>
      </div>
      <a href="#top">Back to top <IconArrowUp size={16} /></a>
    </footer>
  );
}

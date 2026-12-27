"use client";

import { useState } from "react";
import { IconCheck, IconCopy, IconTerminal2 } from "@tabler/icons-react";
import "./command.css";

const install = "curl -fsSL https://github.com/Klema4/boots/releases/latest/download/install.sh | bash";

export function ServerCommand({ command = install }: { command?: string }) {
  const [feedback, setFeedback] = useState("");
  const [program, ...args] = command.split(" ");

  async function copy() {
    try {
      await navigator.clipboard.writeText(command);
      setFeedback("Copied");
    } catch {
      setFeedback("Select the command to copy it manually.");
    }
  }

  return (
    <div className="command">
      <div className="shell-bar">
        <IconTerminal2 size={19} aria-hidden /> Server terminal
        <button aria-label="Copy command" type="button" onClick={copy}>
          {feedback === "Copied" ? <IconCheck /> : <IconCopy />}
          <span role="status">{feedback === "Copied" ? "Copied" : "Copy"}</span>
        </button>
      </div>
      <pre><code><b>{program}</b>{" "}{args.join(" ").split("/").map((part, index) =>
        <span key={index}>{index > 0 && <>/<wbr /></>}{part}</span>
      )}</code></pre>
      {feedback && feedback !== "Copied" && <div role="alert">{feedback}</div>}
    </div>
  );
}

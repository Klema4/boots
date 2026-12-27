// Take a public, credential-free snapshot from a disposable local Boots instance.
import { execFileSync, spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { once } from "node:events";

const temp = await mkdtemp(join(tmpdir(), "boots-catalog-"));
const address = "127.0.0.1:18589";
const url = "http://" + address;
const options = {
  cwd: "..",
  env: {
    BOOTS_DATA_DIR: temp,
    BOOTS_ENV_FILE: join(temp, "secrets.env"),
    BOOTS_LISTEN: address,
    BOOTS_PUBLIC_URL: url,
  },
};

const binary = "./target/debug/boots-server";
let server;
try {
  const setup = execFileSync(binary, ["setup", "--non-interactive"], options);
  const code = setup.toString().match(/Code:\s+([A-F0-9]{32})/)[1];
  server = spawn(binary, ["serve"], { ...options, stdio: "inherit" });
  for (let i = 0; i < 50; i++) {
    await sleep(100);
    if (server.exitCode !== null) throw new Error("Cannot start the temporary server");
    if (await fetch(url + "/health").catch(() => null)) break;
  }
  const login = await fetch(url + "/v1/pairing/complete", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ code }),
  });
  const { device_token } = await login.json();
  const catalog = await fetch(url + "/v1/connectors/catalog", {
    headers: { Authorization: "Bearer " + device_token },
  });
  const { providers, mcp_presets } = await catalog.json();
  const entries = [
    ...providers.filter(p => p.id !== "mcp").map(p => [p.name, p.category, "Built-in", p.description, p.id]),
    ...mcp_presets.map(p => [p.name, p.category, "MCP", p.description, p.id.replace(/^mcp_/, "")]),
  ].sort(([a], [b]) => a.localeCompare(b, "en"));
  for (const row of entries) {
    if (row[4] === "gmail") row[4] = "google_gmail";
    if (!existsSync("../mobile/assets/connectors/" + row[4] + ".png")) row[4] = "";
  }
  await writeFile("components/catalog.json", "[\n" + entries.map(row => "  " + JSON.stringify(row)).join(",\n") + "\n]\n");
  console.log("Exported %d connectors.", entries.length);
} finally {
  if (server?.exitCode === null) {
    server.kill();
    await once(server, "exit");
  }
  await rm(temp, { recursive: true, force: true });
}

import Link from "next/link";
import { ServerCommand } from "../../../components/ServerCommand";
import { apps, repo } from "../../../components/releases";
import { ComputerGuide } from "./computers";

export const development = {
  slug: "development", title: "Build from source",
  intro: "For developers testing changes to Boots on a single computer.",
  source: "docs/development.md",
  body: <>
    <h2>Prepare your computer</h2>
    <p>Install Git and Rust 1.100 or newer. The desktop app needs Xcode on macOS and Visual Studio Build Tools with C++ on Windows. On Debian or Ubuntu, install the packages listed in <code>scripts/linux-packages.txt</code> after cloning the repository. Check the <a href="https://github.com/Klema4/boots/blob/main/docs/development.md#desktop-app">desktop build instructions</a> for your system.</p>
    <h2>Start a new server</h2>
    <pre>{`git clone https://github.com/Klema4/boots.git
cd boots
cargo run -p boots-server -- setup`}</pre>
    <p>For a first run on your computer, enter <code>http://127.0.0.1:8080</code> as the server URL. Add an OpenRouter key or skip it for test replies. Save the one-time pairing code and start the server.</p>
    <pre>cargo run -p boots-server</pre>
    <p>Keep this terminal open. Visiting <a href="http://127.0.0.1:8080/health"><code>/health</code></a> on the same machine should return <code>ok</code>.</p>
    <h2>Pair the desktop app</h2>
    <p>Open another terminal in the boots folder. Start the app, enter the URL from setup and paste your pairing code.</p>
    <pre>cargo run -p boots-gpui</pre>
    <p>If the code expires during the build, run the command below in a separate terminal. Each code works once for 15 minutes. Only run setup when creating a new server.</p>
    <pre>cargo run -p boots-server -- pair</pre>
  </>,
};

export const articles = [
  {
    slug: "start", title: "Get started", avatar: "hexagon", color: "#ff941c",
    intro: "Install the Boots server in one line, get the app and pair your first device.",
    source: "docs/server.md",
    body: <>
      <h2>1. Install the server</h2>
      <p>Paste this line into the terminal on your 64-bit Linux server. A VPS, a home server or a Raspberry Pi that stays on will work.</p>
      <ServerCommand />
      <p>Already have an invitation? <a href="#apps">Skip to the app</a> and connect with the address and invitation you received.</p>
      <p>The <a href={repo + "/blob/main/scripts/install.sh"}>installer</a> can install Docker with your approval. It downloads Boots, starts the server and checks that your devices can reach it.</p>
      <h3>Choose how you’ll connect</h3>
      <ul>
        <li><strong>Home network</strong> works on trusted home Wi-Fi. Traffic is unencrypted. Keep the port private.</li>
        <li><strong>My own domain</strong> sets up HTTPS for you. Point your domain at the server first and make ports 80 and 443 available. Pick this for remote access or <Link href="/docs/computers/">bot computers</Link>.</li>
        <li><strong>My own proxy</strong> uses your existing <a href={repo + "/blob/main/docs/server.md#your-own-proxy"}>proxy or tunnel</a>. Enter the public HTTPS address and enable WebSockets.</li>
      </ul>
      <p>Enter an <a href="https://openrouter.ai/keys">OpenRouter key</a> for server replies, or press Enter to choose a personal model later. Leave the installer’s QR code and server address on screen.</p>

      <h2 id="apps">2. Get the app</h2>
      <ul>
        {apps.map(({ name, files, setup }) => (
          <li key={name}><strong>{name}</strong> · {files.map(([label, file], i) =>
            <span key={file}>{i > 0 && " or "}<a href={repo + "/releases/latest/download/" + file}>{label}</a></span>
          )}. {setup}</li>
        ))}
      </ul>
      <p>See <a href={repo + "/blob/main/docs/apps.md"}>installation help for your device</a> for system requirements and iPhone signing instructions.</p>

      <h2 id="pair">3. Connect to your server</h2>
      <p><strong>On a phone</strong>, scan the installer’s QR code with the camera. <strong>On desktop</strong>, open Boots, enter the server address and the code below the QR, then choose <strong>Connect</strong>.</p>
      <p>This code signs you in as the admin. Keep it private. It works once for 15 minutes. To get a new admin code, run <code>~/boots/boots pair</code> on the server. If you installed as root, use <code>/opt/boots/boots pair</code>.</p>
      <p>For your next device, open <strong>Settings → Account</strong> on desktop and choose <strong>Connect a phone</strong> or <strong>Copy my device code</strong>. To give someone else their own account, <Link href="/docs/sharing/">send an invitation</Link>.</p>

      <h2>4. Send a first message</h2>
      <p>Open your private bot and ask “Can you give me three ideas for dinner?” If you skipped the server key, <Link href="/docs/models/">choose a personal model</Link> first. Without a model, you’ll only get test replies.</p>
      <p><strong>No QR code?</strong> Run <code>~/boots/boots check</code> on the server. Check the address from your device, then run <code>~/boots/boots pair</code> once the address works.</p>
    </>,
  },
  {
    slug: "models", title: "Choose a model", avatar: "cat", color: "#ad83fe",
    intro: "Pick who answers a chat and whose account pays for it, on desktop or mobile.",
    source: "docs/model-providers.md",
    body: <>
      <h2>Try a private chat without a key</h2>
      <p>Open <strong>Settings → Models → Personal model providers</strong>. Pick <strong>Kilo Free</strong>, name the connection and choose <strong>Connect</strong>. In a private chat, click the icon beside Send or tap <strong>+ → Models</strong> on mobile. Select your connection, choose a model and send a short message.</p>
      <h2>Use your own API account</h2>
      <p>Choose the provider in the same settings, name the connection, enter the key and click <strong>Save key</strong>. Use HTTPS when saving keys remotely. The server stores the key and uses it to contact the provider. A failed request won’t switch to server credits.</p>
      <p>For <Link href="/docs/computers/">bot computers</Link> or <Link href="/docs/routines/">routines</Link>, choose a model that supports function calls and enable <strong>Use Boots tools</strong> when connecting. Tools start off for Kilo Free. To change the setting later, remove the connection and add it again.</p>
      <h2>Server replies</h2>
      <p>During setup, enter an <a href="https://openrouter.ai/keys">OpenRouter key</a>. Pick a chat model in <strong>Settings → Models</strong>. Set a spending limit on the key. As an admin, you can turn on <strong>Limit server models</strong>, choose the models and select <strong>Save access</strong>. This controls what people can use with server credits.</p>
      <h2>Desktop accounts and local models</h2>
      <p>Open a private bot on desktop and select the logo beside Send. Choose a model under a signed-in Codex, Claude Code, OpenCode, GitHub Copilot or Antigravity account. If it’s missing, open Provider settings, sign in through the provider’s CLI and choose Refresh.</p>
      <p>For a local model, start Ollama or LM Studio and load a model. Select it in the same picker. To use a desktop provider from a <Link href="/docs/devices/">paired phone</Link>, turn on <strong>Use on my phone</strong> for that provider and keep the computer awake with Boots open.</p>
      <p>The choice is saved for this bot on this device. Keep the desktop app open until the reply finishes. To switch back, choose <strong>Boots server</strong>.</p>
      <h2>Where your messages go</h2>
      <p>Your server stores the conversation. The selected provider receives the context it needs to respond. That can include earlier messages, attachments, instructions and relevant memories. Shared bots, Discord and scheduled AI tasks use the server key.</p>
    </>,
  },
  {
    slug: "computers", title: "Bot computers", avatar: "bear", color: "#83dccc",
    intro: "Give each private bot a Linux VM or container. Run Python, save files and take control of its desktop.",
    source: "server/runner-protocol.md#in-app-setup",
    body: <ComputerGuide />,
  },
  {
    slug: "memory", title: "Manage memory", avatar: "cloud", color: "#86ceff",
    intro: "See what a bot remembers, fix an outdated note or remove it across bots.",
    source: "docs/people.md#share-a-bot",
    body: <>
      <h2>Save a preference</h2>
      <p>Try “Remember that my studio newsletter subject lines should stay under 45 characters.” With a model that supports Boots tools, you can ask for a save directly. On desktop you can also right-click the bot, open <strong>Memory</strong>, type the fact and choose <strong>Add</strong>.</p>
      <h2>Check exactly what was saved</h2>
      <p>Open <strong>Memory</strong> and search for “newsletter”. Each entry shows its scope. The bot’s name means the note belongs to that bot. <strong>All bots</strong> means it applies across your private bots. Personal API and desktop replies skip automatic memory extraction, so save important preferences explicitly.</p>
      <h2>Change or remove a note</h2>
      <p>For a bot you own, choose <strong>Edit</strong> on the entry, correct it and save. To remove an entry, select the trash icon and confirm. Check the scope before confirming <strong>Delete for all bots</strong>.</p>
      <p>Deleting a note leaves earlier messages in chat. Before <Link href="/docs/sharing/">sharing a bot</Link>, review both its memory and its conversation history. Keep passwords in <Link href="/docs/vault/">Vault</Link>.</p>
    </>,
  },
  {
    slug: "connectors", title: "Connect your apps", avatar: "flower", color: "#a7e548",
    intro: "Link a calendar, mailbox or other service and choose what your bot can do.",
    source: "docs/features.md#connectors",
    body: <>
      <h2>Pick a connection</h2>
      <p>Find a service in the <Link href="/connectors/">connector directory</Link>. Built-in connections run through Boots. MCP entries use a remote tool server. Some services offer both.</p>
      <h2>Give your bot access</h2>
      <p>Open <strong>Connectors</strong> in the app. Find your service, then follow its sign-in or token instructions. Choose it for the bot that needs it. New connections start with read access. Enable changes only when you want the bot to write to the service.</p>
      <h2>Choose the right permission</h2>
      <p>Leave a calendar read-only if you just need a daily agenda. To create events, allow changes for that connection. A <Link href="/docs/computers/">bot computer</Link> can stay offline while the server uses your connector. For a single JSON endpoint with an API key, try <Link href="/docs/vault/">Vault</Link>.</p>
      <h2>Try it with a calendar</h2>
      <p>Connect Google Calendar and ask “When do I have an hour free tomorrow?” Once you like the result, ask for a <Link href="/docs/routines/">morning routine</Link>.</p>
      <h2>If sign-in ends on a page that won’t open</h2>
      <p>When your server runs on another machine without a public URL, the browser may redirect to an unreachable address. For supported MCP sign-ins, copy that final address back into Boots to finish.</p>
    </>,
  },
  {
    slug: "routines", title: "Schedule a routine", avatar: "ghost", color: "#ff758c",
    intro: "Get a useful answer in the same chat each morning, even with your laptop closed.",
    source: "docs/features.md#routines",
    body: <>
      <h2>Ask in a private chat</h2>
      <p>Choose a model that supports Boots tools. Start with “Remind me tomorrow at 3 PM to call Alex.” A simple reminder can run without a model once scheduled.</p>
      <h2>Use a connected app</h2>
      <p>With a calendar connected, try “Every Monday at 8 AM, summarize my meetings for the week.” Keep the server running and configure its OpenRouter key for scheduled tasks that need a model.</p>
      <h2>Check the next run</h2>
      <p>Open <strong>Chats → Routines</strong> for that bot. You can run it now, pause it, resume it or review its last 20 results. New results appear in the private chat where you made the request.</p>
      <h2>If a result is missing</h2>
      <p>Check that the server is running and the saved time zone is correct. If the server was offline, missed runs combine into one when it starts again. While a bot is shared, new results go to the owner’s private routine history.</p>
      <p>Automated runs use built-in connectors. A write needs permission on the connection and the specific action in the routine. Custom MCP tools are excluded.</p>
    </>,
  },
  {
    slug: "vault", title: "Use Vault", avatar: "bunny", color: "#ffba62",
    intro: "Save a password or API key and choose which report a private bot can read.",
    source: "docs/vault.md",
    body: <>
      <h2>Save a credential</h2>
      <p>Use a trusted Boots server over HTTPS. In a private bot you own, open <strong>+ → Vault → Add item</strong>. Choose <strong>Password</strong> or <strong>API key</strong>. Give it a name such as <code>REPORTS_TOKEN</code> and enter the value in the masked field.</p>
      <p>Keep the original in your password manager. Boots won’t show a saved value again. Each bot has its own vault and bot access starts off.</p>
      <h2>Allow a specific API request</h2>
      <p>Enable bot access for the item and enter the exact public HTTPS address of a trusted JSON report. Use a read-only token. Add a hint like “Weekly sales totals” and ask the bot for those totals.</p>
      <p>Boots adds the credential to the request on the server. The model receives the returned JSON, so check what the report contains. To stop future requests, turn off access for that item. If the key leaks, revoke it with the service.</p>
      <h2>Handle a request in chat</h2>
      <p>If a bot asks for a credential, choose <strong>Open</strong> on the latest request. Review the destination, fill in the secure form and select <strong>Save &amp; continue</strong>. Never paste a secret into a chat, a hint or a bot’s instructions.</p>
      <p><Link href="/docs/sharing/">Sharing a bot</Link> suspends vault access. Earlier messages may still contain details from a report.</p>
    </>,
  },
  {
    slug: "devices", title: "Phones and Discord", avatar: "robot", color: "#65bcff",
    intro: "Continue a conversation on your phone or ask your bot from Discord.",
    source: "docs/features.md#chat-with-bots-on-discord",
    body: <>
      <h2>Connect a phone</h2>
      <p><Link href="/docs/start/#apps">Install the Android or iPhone app</Link>. For your first device, scan the server installer’s QR code. To add a phone to an existing account, open <strong>Settings → Account → Connect a phone</strong> on desktop and scan that code instead.</p>
      <p>Your phone needs to reach the address in the code. For a home network, join the same Wi-Fi. Away from home, use the server’s HTTPS address or follow the <a href="https://github.com/Klema4/boots/blob/main/docs/server.md#reach-a-server-at-home-from-outside">remote access guide</a>.</p>
      <h2>Choose a model on your phone</h2>
      <p>Open a private chat and tap <strong>+ → Models</strong>. Personal API accounts work through the server. For a provider under <strong>On your computer</strong>, enable <strong>Use on my phone</strong> in desktop model settings, then keep Boots running there.</p>
      <h2>Connect Discord</h2>
      <p>Create an application in the <a href="https://discord.com/developers/applications">Discord developer portal</a>. Generate a bot token and enter it in the Discord connector in Boots. Enable <strong>Chat with bots</strong> and add the app to your account or server.</p>
      <p>Use <code>/bot</code> to choose a bot and <code>/ask</code> to send a question. Use <code>/new</code> to start fresh or <code>/stop</code> to stop a reply. Your Discord app answers its owner using server credits. You’ll find the same chats in Boots.</p>
    </>,
  },
  {
    slug: "sharing", title: "Share a bot", avatar: "heart", color: "#ff97bf",
    intro: "Invite someone to your server and decide which conversations to share.",
    source: "docs/people.md",
    body: <>
      <h2>Invite a new member</h2>
      <p>As an admin, open <strong>Settings → Account → Server access → Copy invitation</strong>. Send the invitation and server address privately. It works once for 24 hours. Device codes give access to your existing account, so keep those to yourself.</p>
      <h2>Review the bot first</h2>
      <p>A shared bot includes its full chat history, attachments and memory. Create a fresh bot if you want to keep earlier conversations private.</p>
      <h2>Choose who can join</h2>
      <p>Open the bot and select the share icon in its chat header. Click Share next to a member. They can now start chats and add memories. To end their access, select Remove.</p>
      <h2>What changes in shared chats?</h2>
      <p>Replies use the server model. Personal instructions, your personal connectors and memories for all bots stay out of shared chats. <Link href="/docs/vault/">Vault</Link> and <Link href="/docs/computers/">bot computers</Link> are for private bots only.</p>
      <p>Admins can share their own bot with <strong>Everyone on this server</strong>. This includes future members. Check that the entire history is suitable before enabling it.</p>
    </>,
  },
];

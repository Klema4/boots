import Link from "next/link";

export const articles = [
  {
    slug: "start", title: "Get started", avatar: "hexagon", color: "#ff941c",
    intro: "Build the server and desktop app on the same computer, then pair them.",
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
  },
  {
    slug: "models", title: "Choose a model", avatar: "cat", color: "#ad83fe",
    intro: "Use one provider for your server or a different account for a private desktop chat.",
    source: "docs/features.md#answers-from-your-subscription",
    body: <>
      <h2>Server replies</h2>
      <p>During setup, enter an <a href="https://openrouter.ai/keys">OpenRouter key</a>. Pick a chat model in <strong>Settings → Models</strong>. Everyone using the server shares the same key, so set a spending limit on it.</p>
      <h2>Desktop subscriptions</h2>
      <p>Open a private bot on desktop and select the logo beside Send. Choose a model under a signed-in Codex, Claude Code or Antigravity account. If it’s missing, open Provider settings, sign in through the provider’s CLI and choose Refresh.</p>
      <p>The choice is saved for this bot on this device. Keep the desktop app open until the reply finishes. To switch back, choose <strong>Boots server</strong>.</p>
      <h2>Where your messages go</h2>
      <p>Your server stores the conversation. The selected provider receives the context it needs to respond. That can include earlier messages, attachments, instructions and relevant memories. Shared bots and scheduled AI tasks use the server key.</p>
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
    </>,
  },
  {
    slug: "devices", title: "Phones and Discord", avatar: "robot", color: "#65bcff",
    intro: "Continue a conversation on your phone or ask your bot from Discord.",
    source: "docs/features.md#chat-with-bots-on-discord",
    body: <>
      <h2>Connect a phone</h2>
      <p>Follow the <a href="https://github.com/Klema4/boots/tree/main/mobile">Android or iPhone build guide</a>. Your phone needs a reachable server address. The local test address 127.0.0.1 points to the phone itself.</p>
      <p>For a trusted home network, start the source build with <code>BOOTS_LISTEN=0.0.0.0:8080 cargo run -p boots-server</code> on macOS or Linux. Use the computer’s LAN address on your phone. Home network traffic is unencrypted. For remote use, follow the <a href="https://github.com/Klema4/boots/blob/main/docs/server.md#reach-a-server-at-home-from-outside">remote access guide</a>.</p>
      <p>On desktop, open <strong>Settings → Account → Connect a phone</strong> and scan the code. If the QR code points to a local test address, enter the reachable address and device code manually.</p>
      <h2>Connect Discord</h2>
      <p>Create an application in the <a href="https://discord.com/developers/applications">Discord developer portal</a>. Generate a bot token and enter it in the Discord connector in Boots. Enable <strong>Chat with bots</strong> and add the app to your account or server.</p>
      <p>Use <code>/bot</code> to choose a bot and <code>/ask</code> to send a question. Your Discord app answers its owner. You’ll find the same chats in Boots.</p>
    </>,
  },
  {
    slug: "sharing", title: "Share a bot", avatar: "heart", color: "#ff97bf",
    intro: "Invite someone to your server and decide which conversations to share.",
    source: "docs/people.md",
    body: <>
      <h2>Invite a new member</h2>
      <p>As an admin, open <strong>Settings → Account → Copy invitation</strong>. Send the invitation and server address privately. It works once for 24 hours. Device codes give access to your existing account, so keep those to yourself.</p>
      <h2>Review the bot first</h2>
      <p>A shared bot includes its full chat history, attachments and memory. Create a fresh bot if you want to keep earlier conversations private.</p>
      <h2>Choose who can join</h2>
      <p>Open the bot and select the share icon in its chat header. Click Share next to a member. They can now start chats and add memories. To end their access, select Remove.</p>
    </>,
  },
];

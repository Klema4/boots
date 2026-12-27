<div align="center">

<img src="mobile/assets/icon.png" width="96" alt="">

# Boots

**Your own AI bots, on your own server, on all your devices.**

[Start the server](#1-start-the-server) · [Get the app](#2-get-the-app) · [Connect](#3-connect-them) · [What it can do](#what-it-can-do) · [Docs](#documentation)

<img src="docs/images/desktop.jpg" width="860" alt="The desktop app with a list of bots and a chat about weekend plans">

</div>

Boots is a server that you run and apps that talk to it. You make bots with their own look, instructions and memory, connect them to the services you use, and chat with them from your phone, your computer or Discord. The server is a single small program: it needs about 10 MB of memory and runs well on a Raspberry Pi.

## 1. Start the server

You need a machine with 64-bit Linux that stays on: a VPS, a home server or a Raspberry Pi 3 and newer. Run this on it:

```bash
curl -fsSL https://github.com/Klema4/boots/releases/latest/download/install.sh | bash
```

It installs Docker if you agree and shows a QR code once your server address works.

<details>
<summary><b>Question 1: How will your devices reach the server?</b></summary>
<br>

| Answer | When to pick it | What you need |
| --- | --- | --- |
| **Home network** | A Raspberry Pi or a computer at home | A trusted local network. Traffic is unencrypted |
| **My own domain** | A VPS | A domain whose DNS record points to the server, and open ports 80 and 443. HTTPS is set up for you |
| **My own proxy** | Apache, nginx, Cloudflare Tunnel or similar already runs there | [Forward requests and WebSockets](docs/server.md#your-own-proxy) to the local address the installer prints |

Want to reach a server at home from anywhere, without a domain? See [Reach it from outside](docs/server.md#reach-a-server-at-home-from-outside).

</details>

<details>
<summary><b>Question 2: Which model should answer?</b></summary>
<br>

The default server provider is [OpenRouter](https://openrouter.ai). [Create a key](https://openrouter.ai/keys), set a spending limit and paste the key. In **Settings → Models**, admins can choose which models everyone can use with server credits. Each person can also [connect their own providers](docs/model-providers.md) for private chats.

You can skip the server key. Try **Settings → Models → Personal model providers → Kilo Free** without a key, or use an account or model on your computer. To use a desktop provider from your phone, turn on **Use on my phone** and keep Boots open on the computer. Without a configured provider, bots only send test replies.

</details>

<details>
<summary><b>I would rather not run a script from the internet</b></summary>
<br>

[Read it first](scripts/install.sh), or do what it does by hand: [Docker Compose](docs/server.md#docker-compose-by-hand) or [a single program without Docker](docs/server.md#without-docker). The image is `ghcr.io/klema4/boots-server`.

</details>

## 2. Get the app

These links always lead to the newest version.

| Device | Download | First start |
| --- | --- | --- |
| **Android** | [Boots-Android.apk](https://github.com/Klema4/boots/releases/latest/download/Boots-Android.apk) | Allow your browser to install apps when the phone asks |
| **macOS** | [Boots-macOS.dmg](https://github.com/Klema4/boots/releases/latest/download/Boots-macOS.dmg) | Allow it in **System Settings → Privacy & Security → Open Anyway** |
| **Windows** | [Boots-Windows.exe](https://github.com/Klema4/boots/releases/latest/download/Boots-Windows.exe) | Choose **More info → Run anyway** |
| **Debian, Ubuntu** | [Boots-Linux-amd64.deb](https://github.com/Klema4/boots/releases/latest/download/Boots-Linux-amd64.deb) | `sudo apt install ./Boots-Linux-amd64.deb` |
| **Other Linux** | [Boots-Linux-amd64.tar.gz](https://github.com/Klema4/boots/releases/latest/download/Boots-Linux-amd64.tar.gz) | Unpack it and run `usr/bin/boots-companion` |
| **iPhone** | [Boots-iOS-unsigned.ipa](https://github.com/Klema4/boots/releases/latest/download/Boots-iOS-unsigned.ipa) | Needs one extra tool, see [iPhone](docs/apps.md#iphone) |

The systems warn you because Boots is not registered with Apple, Google or Microsoft. More in [Apps](docs/apps.md).

## 3. Connect them

- **Phone:** scan the QR code that the installer showed with the camera.
- **Computer:** enter the server address and the code below it.

A code works once and for 15 minutes. Get another one on the server any time:

```bash
~/boots/boots pair
```

Once one device is connected, add the others in the app: **Settings → Account**. To let other people in, [invite them](docs/people.md).

## Look after the server

If you installed as root, the folder is `/opt/boots` instead of `~/boots`.

| Command | What it does |
| --- | --- |
| `~/boots/boots update` | Gets the newest version. Chats and settings stay |
| `~/boots/boots backup` | Saves chats and settings to one file |
| `~/boots/boots restore FILE` | Puts a backup back, also on another machine |
| `~/boots/boots logs` | Shows what the server says |
| `~/boots/boots help` | Shows the rest |

## What it can do

- **Bots of your own.** Pick a shape, a face and a color, write instructions, choose a model. Each bot remembers what you tell it.
- **[Vault](docs/vault.md).** Save passwords, API keys and PostgreSQL URLs for a private bot. Grant access to specific HTTPS endpoints or databases from its Docker computer.
- **350+ connectors.** Calendars, mail, notes, code, smart home and more. New ones can only read until you allow changes.
- **Routines.** "Summarize my calendar every Monday at 8:00." They run on the server, even when your devices are off.
- **Discord.** Link your own Discord app and chat with your bots there.
- **Bots that work together.** "Ask Petra to review this title."
- **Shared bots.** Invite people to your server and share a bot with its chats.
- **Computers for bots.** Give a bot a separate Linux machine where it can run commands and use a desktop.
- **[Model providers](docs/model-providers.md).** Use Codex, Claude Code, Antigravity, OpenCode, GitHub Copilot, Ollama or LM Studio from your computer or paired phone. Connect API accounts on either device.

[How to use all of this](docs/features.md)

## Documentation

| | |
| --- | --- |
| [Server](docs/server.md) | Domains, access from outside, settings, backups, problems |
| [Apps](docs/apps.md) | Installing and updating on each system |
| [Features](docs/features.md) | Connectors, Discord, routines, models, bot computers |
| [People and sharing](docs/people.md) | Invitations, shared bots, who sees what |
| [Development](docs/development.md) | Building from source, how the code is laid out |
| [Releasing](docs/releasing.md) | Publishing a new version |

## Contributing

Bug reports, ideas and pull requests are welcome, see [CONTRIBUTING.md](CONTRIBUTING.md). Report security problems [privately](SECURITY.md).

## License

[Apache-2.0](LICENSE)

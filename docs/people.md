# People and sharing

*[Česky](people.cs.md)*

The first account is the admin. Set your name and picture in **Settings → Account**. Others also see a short ID, so two people with the same name can be told apart.

## Let someone in

Admins manage **Server access** in **Settings → Account** on desktop or **Settings** on mobile. **Public registration** starts off on a new installation. Turning it on lets people join without an invitation. If a server password is configured, they still need it. Turning it off keeps current accounts and invitations active. The server saves your choice immediately, including across restarts.

New members get their own private bot. They can also see bots shared with **Everyone on this server**, including their history. Your private chats stay private.

| You want to | What to do |
| --- | --- |
| Invite a person | In **Server access**, choose **Copy invitation**. Send the server address and code privately. The recipient enters both and chooses **Connect** within 24 hours |
| Connect your other computer | Choose **Copy my device code** and use it there within 15 minutes. The code gives full access to your account, including admin rights |
| Connect your phone | Choose **Connect a phone** and scan the QR code |
| Let people sign up by themselves | Enable **Public registration** and tell people the server address. They choose **Create a new account** on the first screen. You can require a [server password](server.md#settings) |

Each code works once. The join password is only for signing up. Devices stay signed in for 90 days. Before you sign out, get a new code or keep another device signed in.

Set a spending limit for the shared OpenRouter key. In **Settings → Models**, admins can restrict which models use it. People can also [add personal keys](features.md#openrouter-keys-and-server-models) or [connect their computer to a phone](features.md#answers-from-your-subscription) for their own messages.

## Share a bot

Open the bot, click the share icon in the header of the chat, or choose **Share bot** in its menu. Click **Share** next to a person. The bot appears in their app right away.

**The person sees the whole history of the bot, including images, attachments and its memory.** To start clean, make a new bot. Your personal instructions, the memory for all your bots and your connectors are not used in shared chats, but earlier answers may contain something from them. Never put secrets in the instructions of a bot.

- Members can open and start chats, write, react and add memories. The owner manages access and settings and can delete chats and memories.
- **Remove** ends the access. It cannot take back what somebody already copied.
- An admin can turn on **Everyone on this server** for their own bot. That includes people who join later.
- Others see your message once it is saved, and the answer once it is finished. One chat writes one answer at a time.

Each person can choose a model beside Send on their own computer. For example, you can use Codex and a friend can use Claude in the same chat. Your subscription answers your messages only. The selected provider receives the shared conversation and everyone in the chat sees the replies. Desktop subscriptions in shared chats receive no private instructions, memory context or Boots tools. Personal API keys remain limited to private chats.

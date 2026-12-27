# People and sharing

*[Česky](people.cs.md)*

The first account is the admin. Set your name and picture in **Settings → Account**. Others also see a short ID, so two people with the same name can be told apart.

## Let someone in

| You want to | What to do |
| --- | --- |
| Invite a person | As an admin, choose **Settings → Account → Copy invitation**. Send the server address and the code privately. It works for 24 hours. The person gets their own account with a private bot |
| Connect your other computer | Choose **Copy my device code** and use it there within 15 minutes. The code gives full access to your account, including admin rights |
| Connect your phone | Choose **Connect a phone** and scan the QR code |
| Let people sign up by themselves | Turn on `BOOTS_ALLOW_REGISTRATION` and set `BOOTS_JOIN_PASSWORD`, see [Settings](server.md#settings). They choose **Create a new account** on the first screen |

Each code works once. The join password is only for signing up. Devices stay signed in for 90 days. Before you sign out, get a new code or keep another device signed in.

Everyone's answers from the server are paid with its one OpenRouter key, so set a spending limit there.

## Share a bot

Open the bot, click the share icon in the header of the chat, or choose **Share bot** in its menu. Click **Share** next to a person. The bot appears in their app right away.

**The person sees the whole history of the bot, including images, attachments and its memory.** To start clean, make a new bot. Your personal instructions, the memory for all your bots and your connectors are not used in shared chats, but earlier answers may contain something from them. Never put secrets in the instructions of a bot.

- Members can open and start chats, write, react and add memories. The owner manages access and settings and can delete chats and memories.
- **Remove** ends the access. It cannot take back what somebody already copied.
- An admin can turn on **Everyone on this server** for their own bot. That includes people who join later.
- Others see your message once it is saved, and the answer once it is finished. One chat writes one answer at a time.

A shared bot always answers with the model of the server, never with your own subscription.

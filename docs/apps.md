# Apps

The newest version of every app is on the [release page](https://github.com/Klema4/boots/releases/latest). The links in the [README](../README.md#2-get-the-app) always lead there. To update, download the app again and install it over the old one. You stay signed in.

Update the server first, then the apps.

Starting with 0.2.6, Boots Desktop checks GitHub Releases at startup and every six hours. **Download** opens the installer download on macOS and Windows or the release page on Linux. **Later** hides that version until you restart the app. Server administrators also see **How to update** when their server reports a new version.

## Android

Download [Boots-Android.apk](https://github.com/Klema4/boots/releases/latest/download/Boots-Android.apk) on the phone and open it. Android asks once whether your browser may install apps. It needs Android 7 or newer and a 64-bit processor, which almost all phones since 2017 have.

If you built the app yourself before, remove it first. Android refuses to replace an app signed with a different key.

## iPhone

Apple lets people install apps only from the App Store or with a certificate, and Boots is not in the App Store. You have two choices.

**With a tool and your Apple ID.** [AltStore](https://altstore.io) and [Sideloadly](https://sideloadly.io) sign [Boots-iOS-unsigned.ipa](https://github.com/Klema4/boots/releases/latest/download/Boots-iOS-unsigned.ipa) with your own Apple ID and install it from a computer. With a free Apple ID the app works for 7 days and then has to be signed again, which AltStore does by itself near your computer. These tools are made by other people, so decide whether you trust them. A separate Apple ID is a good idea.

**From source, on a Mac with Xcode.** See the [phone app](../mobile/README.md#install-on-an-iphone). The same 7 days apply without a paid developer account.

It needs iOS 16.4 or newer. iOS 26 and newer show it with Liquid Glass.

## macOS

Open [Boots-macOS.dmg](https://github.com/Klema4/boots/releases/latest/download/Boots-macOS.dmg) and drag Boots to Applications. It runs on Apple silicon and Intel, on macOS 12 and newer.

macOS blocks the first start, because the app has no Apple certificate. Open **System Settings → Privacy & Security**, scroll down and choose **Open Anyway**. After an update it asks again.

If macOS asks about devices on your local network, allow it. Boots needs it to reach a server at home.

## Windows

[Boots-Windows.exe](https://github.com/Klema4/boots/releases/latest/download/Boots-Windows.exe) is the whole app, nothing gets installed. Put it anywhere you like. When SmartScreen stops it, choose **More info → Run anyway**.

## Linux

On Debian 12, Ubuntu 22.04 and newer:

```bash
curl -fsSLO https://github.com/Klema4/boots/releases/latest/download/Boots-Linux-amd64.deb
sudo apt install ./Boots-Linux-amd64.deb
```

Elsewhere, download [Boots-Linux-amd64.tar.gz](https://github.com/Klema4/boots/releases/latest/download/Boots-Linux-amd64.tar.gz) and unpack it. The program is `usr/bin/boots-companion`. It needs a graphics driver with Vulkan, and works with both Wayland and X11.

## Desktop controls

Press **⌘B** on macOS or **Ctrl+B** on Windows and Linux to show or hide the left sidebar. You can also use **Settings → General → Show sidebar** or **View → Toggle Sidebar** on macOS. Boots remembers the layout.

| | macOS | Windows and Linux |
| --- | --- | --- |
| New chat | ⌘N | Ctrl+N |
| Find a bot | ⌘F | Ctrl+F |
| Settings | ⌘, | Ctrl+, |
| Scroll the chat | Page Up, Page Down | Page Up, Page Down |
| Next or previous control | Tab, ⇧Tab | Tab, Shift+Tab |
| Close a dialog or menu | Esc | Esc |
| Move by words | ⌥← ⌥→ | Ctrl+← Ctrl+→ |
| Delete a word | ⌥⌫ | Ctrl+Backspace |
| Delete to the start of the line | ⌘⌫ | |
| Select all, undo, redo | ⌘A, ⌘Z, ⇧⌘Z | Ctrl+A, Ctrl+Z, Ctrl+Y |
| Full screen | ⌃⌘F | F11 |
| Quit | ⌘Q | Alt+F4 |

Add Shift to a key that moves the caret to select text. Every button can be reached with Tab and pressed with Enter or Space, and screen readers such as VoiceOver and Narrator read its name.

## Connecting

**Joining someone else's server?** Enter the server address and the invitation from the admin, then choose **Connect**. The invitation works once within 24 hours and creates a separate account. If the server allows public registration, choose **Create a new account** instead and enter the server password if required. See [People and sharing](people.md).

**Connecting another device to your account?** Get a device code from a device that is already connected. The server command `~/boots/boots pair` always signs in as the admin.

- **Settings → Account → Connect a phone** in the desktop app shows a QR code. Scan it with the camera of the phone.
- Choose **Copy my device code** in **Settings → Account** on desktop or **Settings → Your devices** on mobile.

A device code works once, for 15 minutes, and gives full access to your account. Keep it private. The device then stays connected for 90 days.

## Where the apps keep data

Chats are on the server. The desktop app keeps its sign-in and look in `~/.config/boots`, on Windows in `%APPDATA%\boots`. The phone keeps the sign-in in its secure storage.

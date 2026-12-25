# Security

## Report a problem

Please do not open a public issue. Use [**Report a vulnerability**](https://github.com/Klema4/boots/security/advisories/new) instead, only the maintainers see it.

Write what an attacker could do, the steps to reproduce it and the version. Try it only on your own server and do not include real tokens or chats of other people. We will reply there, fix it and mention you in the release if you want.

## Supported versions

Only the newest release gets fixes. Update with `~/boots/boots update` and [download the app again](docs/apps.md).

## What to keep in mind when you run a server

- Use HTTPS or a private network such as Tailscale. The **Home network** mode is not encrypted, so never forward its port from the internet.
- A pairing code gives full access to an account. Codes work once and expire, still send them only privately.
- Backups and `.env` contain keys. Connector tokens are encrypted in the database, but the key to them is in the same backup.
- Set a spending limit on the OpenRouter key.
- Download Boots only from [the releases of this repository](https://github.com/Klema4/boots/releases). `SHA256SUMS` there lets you check the files.

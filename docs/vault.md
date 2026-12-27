# Vault

Open a private bot you own and choose **+ → Vault** on desktop or mobile. On desktop you can also right-click the bot and choose **Vault**.

## Add a credential

1. Choose **Add item** and select **Password** or **API key**.
2. Give the item a variable name such as `REPORTS_TOKEN`. Use uppercase letters, digits and underscores. The name is a reference for Boots. Boots never exports it into the bot's shell.
3. Enter the value in the masked field. The eye shows only what you're typing. Keep the original in your password manager because Boots never returns a saved value to a client.
4. Save the item. Bot access starts off. You can search by name, label or hint, change the label without retyping the value, or remove the item.

Each bot has its own vault with space for 100 items. Sharing the bot suspends access to its vault. Making it private again restores access. Other people can read earlier chat messages when you share a bot, including any API data the bot quoted.

## Let a bot read an API

Enable bot access on a credential and enter the **exact HTTPS URL** of a trusted JSON endpoint. For example, give a reporting bot a read-only token and the URL of a weekly sales report. Set the hint to “Weekly sales totals” and ask the bot for those totals.

Boots supports HTTP Basic with a username and password, bearer tokens and `X-API-Key`. Re-enter the value when granting access to a previously stored item or changing the destination or authentication. You can revoke access without re-entering the value.

A bot can also ask for a missing password or key in a private chat. Choose **Open** on the latest request and configure the item in the secure form. **Save & continue** tells the bot that a credential is ready. The acknowledgement contains no value. Never paste passwords into chat, labels, hints, URLs or bot instructions.

The model receives the name, label and hint of enabled items. It can select an item for one GET in a turn. Boots adds the credential on the server. The model cannot change the URL, headers, method or parameters. Boots accepts public HTTPS domain names on port 443, rejects private destinations and redirects, and limits successful JSON replies to 32 KiB. This feature does not sign in through browser forms, run SSH commands or pass credentials to CLI workers, Discord or scheduled routines.

**Choose the endpoint carefully.** The service receives the credential. The model receives the returned JSON, which may contain private information. Boots rejects replies containing a direct copy of the value or Basic header, but a service could encode or transform a value. Use a scoped read-only account, and only enable services and model providers you trust. To invalidate a compromised credential, revoke it at the service.

## Server and recovery

The desktop and mobile apps require HTTPS for remote vault connections. Loopback HTTP is supported for local development. The server receives the submitted value and can decrypt it when authenticating a request. Protect the server and TLS terminator, disable request body logging and restrict access to backups.

At rest, Boots uses [ML-KEM-768](https://csrc.nist.gov/pubs/fips/203/final) to establish a fresh key for each AES-256-GCM envelope. The encrypted catalogue and individual credential values have separate envelopes. Authenticated data binds them to the owner, bot and catalogue revision or item ID. The server opens a value only for the selected request. This design protects a database copy without the key. It does not protect against a compromised server or provide end-to-end encryption.

The server creates a 64-byte private seed on the first write. The supplied Docker Compose configuration stores it in `/etc/boots/vault.key`. Other installations default to `$BOOTS_DATA_DIR/vault.key`. To place it in a separate protected directory, set `BOOTS_VAULT_KEY_FILE` before first use. On Unix the server requires owner-only file permissions. Keep the original key when moving the database. If the file is missing and vault data exists, Boots will refuse to create a replacement.

The standard [server backup](server.md#backups) includes both Docker volumes and therefore the key. Encrypt the backup separately and keep it private. Back up any custom key path separately. Losing the key makes stored credentials unrecoverable.

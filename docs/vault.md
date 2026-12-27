# Vault

Open a private bot you own and choose **+ → Vault** on desktop or mobile. On desktop you can also right-click the bot and choose **Vault**.

## Add a credential

1. Choose **Add item** and select **Password**, **API key** or **PostgreSQL**.
2. Give the item a variable name such as `REPORTS_TOKEN`. Use uppercase letters, digits and underscores. The name identifies the item. A protected variable contains a single-use reference.
3. Enter the value in the masked field. The eye shows only what you're typing. Keep the original in your password manager because Boots never returns a saved value to a client.
4. Save the item. Password and API key access starts off. Selecting PostgreSQL proposes database access. Choose **Off** to store a URL without granting access. You can search by name, label or hint, change the label without retyping the value, or remove the item.

Each bot has its own vault with space for 100 items. Sharing the bot suspends access to its vault. Making it private again restores access. Other people can read earlier chat messages when you share a bot, including any API data the bot quoted.

## Let a bot read an API

Select **HTTPS** under **Bot access** and enter the **exact HTTPS URL** of a trusted JSON endpoint. For example, give a reporting bot a read-only token and the URL of a weekly sales report. Set the hint to “Weekly sales totals” and ask the bot for those totals.

Boots supports HTTP Basic with a username and password, bearer tokens and `X-API-Key`. Re-enter the value when granting access to a previously stored item or changing the destination or authentication. You can revoke access without re-entering the value.

A bot can also ask for a missing password or key in a private chat. Choose **Open** on the latest request and configure the item in the secure form. **Save & continue** tells the bot that a credential is ready. The acknowledgement contains no value. Never paste passwords into chat, labels, hints, URLs or bot instructions.

The model receives the name, label and hint of enabled items. It can select an item for one GET in a turn. Boots adds the credential on the server. The model cannot change the URL, headers, method or parameters. Boots accepts public HTTPS domain names on port 443, rejects private destinations and redirects, and limits successful JSON replies to 32 KiB. This feature does not sign in through browser forms, run SSH commands or pass credentials to CLI workers, Discord or scheduled routines.

**Choose the endpoint carefully.** The service receives the credential. The model receives the returned JSON, which may contain private information. Boots rejects replies containing a direct copy of the value or Basic header, but a service could encode or transform a value. Use a scoped read-only account, and only enable services and model providers you trust. To invalidate a compromised credential, revoke it at the service.

## Use PostgreSQL on a bot's computer

1. Update the server and Companion. In **Settings → Computers**, pair a trusted Linux Docker host with the updated helper and rebuild the worker image from 0.2.1. An admin must turn on **Vault connections**. General web access can stay off. KVM and delegated CLI agents don't support protected variables.
2. In your private bot's **Vault**, choose **Add item → PostgreSQL**. Keep `DATABASE_URL` or name it for the database, such as `REPORTS_DB_URL`. Paste the complete connection URL in the masked field. The format is `postgresql://user:password@db.example.org:5432/reports?sslmode=require`. Percent-encode special characters in the username and password. Keep the URL out of chat and hints.
3. Review **Bot access → PostgreSQL** and save. Try asking “Use REPORTS_DB_URL to list my tables” in the private chat. You can also enable **Also allow a protected computer variable** on an HTTPS item to use its fixed GET from the terminal.

**Use a dedicated database role.** The bot can execute SQL with all of that role’s permissions, including writes. Start with read-only access for reports. Only grant write permissions where needed. Results are available to the model and can be saved by scripts in the workspace. An untrusted script running in the same guest could use a live reference. Only run code and visit sites you trust.

Boots accepts `postgres://` and `postgresql://` with a public DNS name, username, password and database on port 5432 or 6543. Omit query parameters or use `sslmode=require` or `sslmode=verify-full`. Boots always verifies the certificate and hostname. The Linux helper pins a checked public IPv4 address. Connections to private addresses and the Docker host are blocked.

For one shell command the model requests a variable by name, e.g. `vault_env: "REPORTS_DB_URL"`. A script can invoke `boots-vault "$REPORTS_DB_URL" 'SELECT current_database()'` or `boots-vault "$REPORTS_TOKEN"` for HTTPS. The reference works once through `boots-vault`. Passing it directly to psql or an ordinary database driver won't work. Each request opens a fresh connection. Limit queries to small results. Boots returns up to 100 rows, rejects replies above 32 KiB and sends up to 8 KiB of terminal output to the model. A timeout or rejected result can follow a successful write. Check before repeating it.

The paired Linux helper receives the selected credential over the installer channel. It sends the value over stdin to an isolated client inside the guest, under a different Linux user from the shell. The command, its environment and the workspace snapshot never need the original value. Trust the server, paired hosts and their administrators. To revoke access, switch **Bot access** to **Off** or delete the item. Re-enter the value to grant computer access or rename an active variable. A command already dispatched can finish.

## Server and recovery

The desktop and mobile apps require HTTPS for remote vault connections. Loopback HTTP is supported for local development. The server receives the submitted value and can decrypt it when authenticating a request. Protect the server and TLS terminator, disable request and response body logging and restrict access to backups.

At rest, Boots uses [ML-KEM-768](https://csrc.nist.gov/pubs/fips/203/final) to establish a fresh key for each AES-256-GCM envelope. The encrypted catalogue and individual credential values have separate envelopes. Authenticated data binds them to the owner, bot and catalogue revision or item ID. The server opens a value only for the selected request. This design protects a database copy without the key. It does not protect against a compromised server or provide end-to-end encryption.

The server creates a 64-byte private seed on the first write. The supplied Docker Compose configuration stores it in `/etc/boots/vault.key`. Other installations default to `$BOOTS_DATA_DIR/vault.key`. To place it in a separate protected directory, set `BOOTS_VAULT_KEY_FILE` before first use. On Unix the server requires owner-only file permissions. Keep the original key when moving the database. If the file is missing and vault data exists, Boots will refuse to create a replacement.

The standard [server backup](server.md#backups) includes both Docker volumes and therefore the key. Encrypt the backup separately and keep it private. Back up any custom key path separately. Losing the key makes stored credentials unrecoverable.

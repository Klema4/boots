# Contributing

Thank you for wanting to help. Bug reports, ideas, better wording, translations, connectors, bot faces and code are all welcome.

## Report a bug or suggest something

Look through the [issues](https://github.com/Klema4/boots/issues) first, then [open a new one](https://github.com/Klema4/boots/issues/new/choose). For a bug, the most useful things are the steps that lead to it and the versions of the server and the app.

Logs and screenshots can contain chats, tokens and addresses. Remove them before you post.

Report security problems [privately](SECURITY.md), not in an issue.

## Change something

1. For anything bigger than a fix, open an issue first, so we agree on the idea before you spend time on it.
2. Fork the repository and make a branch from `main`.
3. Set up your computer with the [development guide](docs/development.md).
4. Make the change. Keep it to one topic.
5. Run the tests of the parts you changed:

   ```bash
   cargo test -p boots-server
   cargo test -p boots-gpui
   cd mobile && npm run check && npm test
   ```

6. Open a pull request. Say what changes for the person who uses Boots and how you tried it. Add a screenshot when something looks different.

## Good to know

- **Commits** look like `fix(server): keep replies after a disconnect`. The types are `feat`, `fix`, `perf`, `docs`, `test` and `chore`, the scope is the part you changed.
- **Database changes** go to a new file in `server/migrations`. Never edit one that was released.
- **The server and the apps** are updated at different times, so an older app has to keep working with a newer server.
- **Text in the apps** is short, plain English.
- **Connectors** start read-only. Everything that writes needs to be marked as a write. Most REST connectors are one table in `server/src/connectors/rest/catalog`.
- **Faces and shapes** of bots are in `assets/avatars.json`, see [Bot avatars](docs/development.md#bot-avatars).
- **AI tools** are fine. They find their way around with [AGENTS.md](AGENTS.md), so keep it true when you move things. You are responsible for the result, so read it, run it and be able to explain it.

By contributing you agree that your work is released under the [Apache License 2.0](LICENSE). Please follow the [code of conduct](CODE_OF_CONDUCT.md).

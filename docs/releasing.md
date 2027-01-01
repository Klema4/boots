# Releasing

One run of the [Release](../.github/workflows/release.yml) workflow builds the server and all apps, publishes the image to GHCR and creates a release on GitHub. The links in the README and `boots update` then lead to it.

## Once, before the first release

1. **Make the repository public.** Otherwise nobody else can download anything. In **Settings → Advanced Security**, also turn on **Private vulnerability reporting**, which [SECURITY.md](../SECURITY.md) uses.
2. **Create the key of the Android app.** On your computer, with `gh` signed in and a JDK installed:

   ```bash
   scripts/android-key.sh
   ```

   It creates the key, stores it in the secrets of the repository and leaves a copy in `~/boots-android-key`. **Back that folder up.** Without the key you can never update the app that people installed.

## Every release

1. Open **Actions → Release → Run workflow**.
2. Enter a version such as `1.2.0` and run it. It takes a while, mostly for the iPhone and macOS apps.

Pushing a tag does the same: `git tag v1.2.0 && git push origin v1.2.0`.

- **Try it first:** leave the version empty. It only builds, and the files are at the bottom of the page of the run.
- **Preview:** a version like `1.2.0-beta.1` becomes a pre-release. Nobody gets it by updating.
- Use a higher number each time. Android does not install a lower one over a higher one.

## Once, after the first release

GitHub makes new images private. Open your profile on GitHub → **Packages**, and for both **`boots-server`** and **`boots-worker`** open **Package settings → Change visibility → Public**. Then try them on a machine where you are not signed in:

```bash
docker pull ghcr.io/klema4/boots-server:latest
docker pull ghcr.io/klema4/boots-worker:desktop-10
```

You can also publish just the worker image anytime via **Actions → Worker → Run workflow** (for example after changing `vm-runner/worker/Dockerfile`).

## If something fails

A release appears only after all tests pass and everything has built. Fix the problem, then run the same version again.

GitHub charges for the minutes of private repositories, and macOS minutes cost several times more. Public repositories have them for free.

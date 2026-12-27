# Boots website

An English, statically exported Next.js App Router site. Run commands from this directory. The build reads the Boots avatar catalog, local fonts and connector logos from the parent checkout.

## Local development

Use Node.js 22.12+ and npm. The site was tested with Node.js 24.

```sh
npm ci
npm run dev
```

Open [the development server](http://localhost:5187). The sample chats and routines run in the browser with scripted data. They do not connect to a Boots account. The studio saves a standalone SVG locally.

## Build and test

```sh
npm run typecheck
npm run build
npx playwright install chromium
npm test
npm run preview
```

Playwright starts the preview itself if needed. The [production preview](http://127.0.0.1:4187) serves the same files as a static deployment. Publish the contents of `out/` at the site root with directory indexes enabled. Keep the `_next` directory and route-specific text files. No API credentials, database or production Node process are required.

## Deploy on Dokploy

Use the GitHub repository with build path `/`. In **Build**, select **Dockerfile**,
set **Docker File** to `Dockerfile.web` and **Docker Context Path** to `.`.
Leave **Docker Build Stage** empty. Route the domain to container port `80` at `/`.
The website has its own `Dockerfile.web.dockerignore` so no Dokploy patches are needed.

To try the same image locally, run these commands from the repository root.

```sh
docker build -f Dockerfile.web -t boots-web .
docker run --rm -p 127.0.0.1:8080:80 boots-web
```

## Content and assets

- The home page is in `app/page.tsx`. The avatar studio, connector directory and guides are under `app/(pages)`.
- Sharing previews use `app/metadata.ts` and the checked-in `app/boots-crew.png`. After changing `scripts/social-card.html`, the mascots or the fonts, run `npm run social-card` with Playwright Chromium installed and commit the regenerated PNG.
- The homepage and Get started guide share the one-line server installer in `components/ServerCommand.tsx` and the app downloads in `components/releases.ts`. Keep source build instructions under the separate Build from source tab.
- Three.js makes the mascots from the application’s Bézier outlines. GSAP controls the entrance, reactions and scroll effects. WebP renders of the same four characters provide the fallback for reduced motion and unavailable WebGL. The sky is a generated background.
- `scripts/assets.mjs` prepares connector logos and `credits.txt` before development and production builds.

### Refresh the directory

The website ships a snapshot of the connector catalog. To regenerate it after a change to the server, run the following from the repository root.

```sh
cargo build --locked -p boots-server
cd website
npm run catalog
npm run build
```

The catalog script starts a disposable server on 127.0.0.1 port 18589, pairs a temporary device, exports only catalog fields and removes the temporary data. Normal website builds use the checked-in JSON without running Rust.

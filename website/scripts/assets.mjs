import { copyFile, mkdir, readFile, writeFile } from "node:fs/promises";
import catalog from "../components/catalog.json" with {type: "json"};

const dir = "public/connectors";
await mkdir(dir, {recursive: true});
for (const id of new Set(catalog.map(row => row[4]).filter(Boolean))) {
  await copyFile("../mobile/assets/connectors/" + id + ".png", dir + "/" + id + ".png");
}

const notices = {
  "Boots": "../LICENSE",
  "Instrument Sans": "../companion/crates/boots-gpui/assets/OFL.txt",
  "Google Sans Flex": "../mobile/assets/fonts/OFL.txt",
  "Connector marks": "../mobile/assets/connectors/README.md",
  "Tabler icons": "node_modules/@tabler/icons-react/LICENSE",
  "Three.js": "node_modules/three/LICENSE",
  "React": "node_modules/react/LICENSE",
  "React DOM": "node_modules/react-dom/LICENSE",
  "Next.js": "node_modules/next/license.md",
};
const licenses = ["GSAP and @gsap/react\nhttps://gsap.com/standard-license"];
for (const [name, path] of Object.entries(notices)) {
  licenses.push(name + "\n\n" + (await readFile(path, "utf8")).trim());
}
await writeFile("public/credits.txt", licenses.join("\n\n---\n\n") + "\n");

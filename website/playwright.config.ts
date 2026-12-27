import { defineConfig } from "@playwright/test";

const baseURL = "http://127.0.0.1:4187";
export default defineConfig({
  testDir: "./tests",
  use: {
    baseURL,
    reducedMotion: "reduce",
    launchOptions: { args: ["--enable-unsafe-swiftshader"] },
  },
  webServer: {
    command: "npm run preview",
    url: baseURL,
    reuseExistingServer: true,
  },
});

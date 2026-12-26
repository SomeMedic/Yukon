import { defineConfig } from "astro/config";

export default defineConfig({
  srcDir: "./yukon",
  publicDir: "./yukon/public",
  output: "static",
  devToolbar: { enabled: false },
});

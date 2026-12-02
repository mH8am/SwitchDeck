import { defineConfig } from "vite";

export default defineConfig({
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  envPrefix: ["VITE_", "TAURI_"],
  // assetsInlineLimit 0: keep images as real files. Vite would otherwise inline small ones as
  // data: URLs, which the app's content security policy (default-src 'self') blocks.
  build: { target: "es2022", outDir: "dist", assetsInlineLimit: 0 },
});

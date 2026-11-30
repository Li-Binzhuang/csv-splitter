import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// The frontend is a separate build that only talks to `csvx serve` over HTTP.
// No cargo coupling: this config never imports Rust code or the CLI crate.
export default defineConfig({
  plugins: [react()],
  server: {
    port: 5173,
    strictPort: false,
  },
  build: {
    outDir: "dist",
    emptyOutDir: true,
  },
});

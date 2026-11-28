import path from "node:path";
import process from "node:process";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

const host = process.env.TAURI_DEV_HOST;

// https://vite.dev/config/
export default defineConfig(() => ({
  plugins: [react(), tailwindcss()],

  resolve: {
    alias: {
      "@": path.resolve(import.meta.dirname, "./src"),
    },
  },

  // Options propres à Tauri, utilisées par `tauri dev` et `tauri build`.
  // 1. ne pas masquer les erreurs Rust
  clearScreen: false,
  // 2. Tauri attend un port fixe : échouer s'il est pris
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. ne pas surveiller le code Rust
      ignored: ["**/src-tauri/**", "**/crates/**", "**/target/**"],
    },
  },

  // App de bureau : tout est chargé localement, un gros fichier JS n'est pas un problème.
  build: {
    chunkSizeWarningLimit: 2000,
  },

  test: {
    include: ["src/**/*.test.{ts,tsx}"],
  },
}));

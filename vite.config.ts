import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig(({ command }) => ({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: { target: "chrome120", outDir: "dist", chunkSizeWarningLimit: 1200 },
  publicDir: command === "serve" ? "local" : false,
}));

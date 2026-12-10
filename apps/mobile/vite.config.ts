import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1460, strictPort: true },
  build: { target: "safari16", outDir: "dist" },
  test: { environment: "jsdom" },
});

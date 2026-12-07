import tailwindcss from "@tailwindcss/vite";
import vue from "@vitejs/plugin-vue";
import { resolve } from "node:path";
import { defineConfig } from "vite";

export default defineConfig({
  base: "/",
  plugins: [vue(), tailwindcss()],
  resolve: {
    alias: {
      "@": resolve(import.meta.dirname, "src"),
    },
  },
  server: { proxy: { "/ws": { target: "ws://127.0.0.1:7878", ws: true } } },
  build: {
    rollupOptions: {
      input: {
        index: resolve(import.meta.dirname, "index.html"),
        chat: resolve(import.meta.dirname, "chat/index.html"),
        todo: resolve(import.meta.dirname, "todo/index.html"),
        mascot: resolve(import.meta.dirname, "mascot/index.html"),
        pomodoro: resolve(import.meta.dirname, "pomodoro/index.html"),
        ticker: resolve(import.meta.dirname, "ticker/index.html"),
        answer: resolve(import.meta.dirname, "answer/index.html"),
        hud: resolve(import.meta.dirname, "hud/index.html"),
      },
    },
  },
});

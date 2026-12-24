import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig(({ mode }) => ({
  plugins: [
    react(),
    tailwindcss(),
    mode === "fixtures" && {
      name: "fixture-entry",
      transformIndexHtml: {
        order: "pre",
        handler: (html) => html.replace("/src/main.tsx", "/src/fixtures.tsx"),
      },
    },
  ],
  build: { outDir: mode === "fixtures" ? "artifacts/fixture-ui" : "dist" },
  resolve: { tsconfigPaths: true },
  server: {
    host: "127.0.0.1",
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**", "**/.tools/**"] },
  },
}));

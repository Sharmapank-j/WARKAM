import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { fileURLToPath } from "node:url";

export default defineConfig({
  plugins: [react()],
  resolve: {
    alias: {
      "@": fileURLToPath(new URL("./src", import.meta.url)),
    },
  },
  server: {
    port: 5173,
    proxy: {
      "/api": {
        target: "http://127.0.0.1:8787",
        changeOrigin: true,
      },
    },
  },
  build: {
    outDir: "dist",
    sourcemap: false,
    chunkSizeWarningLimit: 700,
    rolldownOptions: {
      output: {
        codeSplitting: {
          groups: [
            {
              name: "react",
              test: /node_modules[\\/](?:react|react-dom)(?:[\\/]|$)/,
              priority: 20,
            },
            {
              name: "radix",
              test: /node_modules[\\/]@radix-ui[\\/]react-/,
              priority: 15,
            },
            {
              name: "query",
              test: /node_modules[\\/](?:@tanstack[\\/]react-query|zustand)(?:[\\/]|$)/,
              priority: 10,
            },
          ],
        },
      },
    },
  },
});

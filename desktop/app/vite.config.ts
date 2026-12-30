import { defineConfig } from "vite";
import solid from "vite-plugin-solid";

export default defineConfig({
  plugins: [solid()],
  server: {
    port: 5183,
    strictPort: true,
    // Desarrollo con `?transporte=http`: mismo origen que `glory-harness web`.
    proxy: {
      "/api": { target: "http://127.0.0.1:8799", changeOrigin: false },
      "/healthz": { target: "http://127.0.0.1:8799", changeOrigin: false },
    },
  },
  build: { target: "es2022", outDir: "dist" },
});

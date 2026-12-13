import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [tailwindcss(), svelte()],
  // No tapar los errores de Rust en la consola.
  clearScreen: false,
  server: {
    // Distinto del de Mixer (1420), para poder desarrollar los dos a la vez.
    port: 1430,
    strictPort: true,
    host: "127.0.0.1",
    watch: { ignored: ["**/src-tauri/**", "**/target/**", "**/crates/**"] },
  },
  build: { target: "es2022", sourcemap: false },
});

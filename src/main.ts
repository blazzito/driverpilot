import { mount } from "svelte";
import App from "./App.svelte";
import { detectMica } from "./lib/mica";
import { initPrefs } from "./lib/prefs.svelte";
import "./styles/app.css";

// Es una app, no una página: sin menú contextual ni recargar en la versión final.
if (!import.meta.env.DEV) {
  addEventListener("contextmenu", (e) => e.preventDefault());
  addEventListener("keydown", (e) => {
    const key = e.key.toLowerCase();
    if (key === "f5" || (e.ctrlKey && ["r", "p", "s", "u"].includes(key))) e.preventDefault();
  });
}

const target = document.getElementById("app");
if (!target) throw new Error("No se encontró el contenedor #app");

initPrefs();
// Si falla, queda el fondo sólido.
detectMica().catch(() => {});
export default mount(App, { target });

import { mount } from "svelte";
import "./lib/ui/theme.css";
import App from "./app/App.svelte";
import { initTheme } from "./lib/ui/theme.svelte";
import { initTextSize } from "./lib/ui/textSize.svelte";

// Set the theme before the first render to avoid a flash.
initTheme();
initTextSize();

const target = document.getElementById("app");
if (!target) throw new Error("#app not found");

export default mount(App, { target });

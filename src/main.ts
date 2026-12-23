import { mount } from "svelte";
import "./lib/ui/theme.css";
import "./lib/ui/colors.css";
import App from "./app/App.svelte";
import { initColor } from "./lib/ui/color.svelte";
import { ignoreForeignDrops } from "./lib/ui/drops";
import { initTheme } from "./lib/ui/theme.svelte";
import { initTextSize } from "./lib/ui/textSize.svelte";

// Set the theme before the first render to avoid a flash.
initTheme();
initColor();
initTextSize();
ignoreForeignDrops();

const target = document.getElementById("app");
if (!target) throw new Error("#app not found");

export default mount(App, { target });

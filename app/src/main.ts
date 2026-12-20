import { mount } from "svelte";
import "./lib/style.css";
import Hud from "./Hud.svelte";
import Pick from "./Pick.svelte";
import Studio from "./Studio.svelte";
import Captions from "./Captions.svelte";

const view: string = (window as any).__VK_VIEW ?? location.hash.slice(1);
const target = document.getElementById("app")!;
document.body.classList.add(["hud", "pick", "captions"].includes(view) ? "transparent" : "opaque");
mount(view === "hud" ? Hud : view === "pick" ? Pick : view === "captions" ? Captions : Studio, { target });

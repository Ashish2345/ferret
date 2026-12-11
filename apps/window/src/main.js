import { mount } from "svelte";
import { getCurrentWindow } from "@tauri-apps/api/window";
import "./app.css";
import Main from "./Main.svelte";
import Quick from "./Quick.svelte";

const label = getCurrentWindow().label;
document.documentElement.dataset.window = label;

export default mount(label === "quick" ? Quick : Main, { target: document.getElementById("app") });

// Svelte 5 (runes). Throwaway spike code (docs/spikes/web-framework.md).
import { gate } from "../../shared/bench.ts";
import { boot } from "../../shared/data.ts";
import { mount } from "svelte";
import App from "./App.svelte";

await gate;
const b = await boot();
mount(App, { target: document.getElementById("app")!, props: { boot: b } });

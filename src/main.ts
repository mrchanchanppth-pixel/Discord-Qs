import { createApp } from "vue";
import '@/theme/style.css';
import App from "./App.vue";

// Disable inspector shortcuts & non-input browser context menus in production release builds
if (import.meta.env.PROD && typeof window !== "undefined") {
  window.addEventListener(
    "contextmenu",
    (event) => {
      const target = event.target as HTMLElement | null;
      const tag = target?.tagName?.toLowerCase();
      if (tag === "input" || tag === "textarea") {
        return;
      }
      event.preventDefault();
    },
    { capture: true }
  );

  window.addEventListener(
    "keydown",
    (event) => {
      const key = event.key.toUpperCase();
      const ctrlOrMeta = event.ctrlKey || event.metaKey;
      const isInspectorShortcut =
        key === "F12" ||
        (ctrlOrMeta && event.shiftKey && (key === "I" || key === "J" || key === "C")) ||
        (ctrlOrMeta && key === "U");

      if (isInspectorShortcut) {
        event.preventDefault();
        event.stopPropagation();
      }
    },
    { capture: true }
  );
}

createApp(App).mount("#app");

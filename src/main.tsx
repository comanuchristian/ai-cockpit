import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { AssistantWindow } from "./AssistantWindow";
import { initTheme } from "./theme";

// Farben setzen, bevor etwas gezeichnet wird.
initTheme();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {/* Schwebendes Assistent-Fenster (assistant.rs) statt der ganzen App */}
    {new URLSearchParams(window.location.search).has("assistant") ? <AssistantWindow /> : <App />}
  </React.StrictMode>,
);

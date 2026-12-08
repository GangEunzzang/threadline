import "@threadline/ui";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./shared/theme";
import { App } from "./app/App";

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}

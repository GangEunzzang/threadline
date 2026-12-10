import "@threadline/ui";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { registerWorker } from "./api";
import { App } from "./App";
import "./base.css";

void registerWorker();

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}

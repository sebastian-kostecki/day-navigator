// Dev-only page (`/kitchen-header.html` under `npm run dev`): not a build input, never shipped.
import React from "react";
import ReactDOM from "react-dom/client";
import "../styles/tokens.css";
import "../styles/layout.css";
import { HeaderKitchen } from "./HeaderKitchen";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <HeaderKitchen />
  </React.StrictMode>,
);

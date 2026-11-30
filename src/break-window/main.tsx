import React from "react";
import ReactDOM from "react-dom/client";
import "../styles/tokens.css";
import { BreakWindow } from "./BreakWindow";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <BreakWindow />
  </React.StrictMode>,
);

// Dev-only page (`/kitchen-gitlab.html` under `npm run dev`): not a build input, never shipped.
import React from "react";
import ReactDOM from "react-dom/client";
import "../styles/tokens.css";
import "../styles/layout.css";
import { GitlabKitchen, GitlabKitchenFrame } from "./GitlabKitchen";

// `?frame`: the tables themselves, loaded by the iframes of the outer page.
const framed = new URLSearchParams(window.location.search).has("frame");

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>{framed ? <GitlabKitchenFrame /> : <GitlabKitchen />}</React.StrictMode>,
);

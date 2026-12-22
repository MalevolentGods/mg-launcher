import { Preview } from "./Preview";
import "./styles.css";
import { createRoot } from "react-dom/client";
import { App } from "./App";
createRoot(document.getElementById("root")!).render(
  "mgPreview" in window ? <Preview /> : <App />,
);

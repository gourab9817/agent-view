import { createRoot } from "react-dom/client";
import { App } from "./App";
import "./styles/tokens.css";

const root = document.getElementById("root");
if (!root) throw new Error("Board mount point is missing.");
createRoot(root).render(<App />);

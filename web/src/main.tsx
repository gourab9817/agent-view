import { createRoot } from "react-dom/client";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { App } from "./App";
import { api } from "./board";
import "./styles/tokens.css";
import "./styles/board.css";
import "./styles/workspace.css";

const root = document.getElementById("root");
if (!root) throw new Error("Board mount point is missing.");
const client = new QueryClient({defaultOptions:{queries:{retry:false,refetchOnWindowFocus:false}}});
const code = new URLSearchParams(location.hash.slice(1)).get("login");
if (code) {
  history.replaceState(null, "", location.pathname);
  try { await api("login", "", {code}); } catch { /* The board shows sign-in instructions. */ }
}
createRoot(root).render(<QueryClientProvider client={client}><App /></QueryClientProvider>);

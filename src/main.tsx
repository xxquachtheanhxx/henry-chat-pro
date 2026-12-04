import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App.tsx";
import MessagePopup from "./MessagePopup.tsx";
import "./styles.css";

const isPopup = "__TAURI_INTERNALS__" in window && getCurrentWindow().label === "message-popup";
ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  isPopup ? <MessagePopup /> : <App />
);

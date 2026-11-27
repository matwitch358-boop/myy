import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import Sphere from "./ui/Sphere";
import Chat from "./ui/Chat";
import "./ui/styles.css";

const label = getCurrentWindow().label;
document.body.dataset.window = label;

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>{label === "chat" ? <Chat /> : <Sphere />}</React.StrictMode>
);

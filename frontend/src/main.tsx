import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import { reportClientError } from "./services/api";
import "./index.css";

window.addEventListener("error", (event) => {
  reportClientError({
    severity: "error",
    source: "frontend",
    error_code: "UNHANDLED_WINDOW_ERROR",
    path: window.location.pathname,
    message: event.message || "Unhandled window error",
    details: {
      filename: event.filename,
      lineno: event.lineno,
      colno: event.colno,
    },
  });
});

window.addEventListener("unhandledrejection", (event) => {
  const reason =
    event.reason instanceof Error ? event.reason.message : String(event.reason);
  reportClientError({
    severity: "error",
    source: "frontend",
    error_code: "UNHANDLED_PROMISE_REJECTION",
    path: window.location.pathname,
    message: reason,
  });
});

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>
);

import { createRoot } from "react-dom/client";
import "@fontsource-variable/jetbrains-mono";
import "./styles/tokens.css";
import "./styles/hud.css";
import "./styles/base.css";
import "./styles/controls.css";
import "./styles/flyout.css";
import "./styles/dashboard.css";
import { DashboardApp } from "./dashboard/DashboardApp";
import { FlyoutApp } from "./flyout/FlyoutApp";

const params = new URLSearchParams(location.search);
const windowKind = params.get("window") ?? "flyout";

// No StrictMode: double-invoked effects would call present() twice on every show.
createRoot(document.getElementById("root")!).render(
  windowKind === "dashboard" ? <DashboardApp /> : <FlyoutApp />,
);

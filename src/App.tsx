import { DynamicIsland } from "./components/island/DynamicIsland";
import { SettingsWindow } from "./components/settings/SettingsWindow";

export default function App() {
  const isSettings =
    new URLSearchParams(window.location.search).get("view") === "settings";

  return isSettings ? <SettingsWindow /> : <DynamicIsland />;
}

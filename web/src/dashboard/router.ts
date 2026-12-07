import { createRouter, createWebHistory } from "vue-router";
import OverviewPage from "./pages/OverviewPage.vue";
import ChatPage from "./pages/ChatPage.vue";
import ToolsPage from "./pages/ToolsPage.vue";
import HudPage from "./pages/HudPage.vue";
import SessionsPage from "./pages/SessionsPage.vue";
import CommandsPage from "./pages/CommandsPage.vue";
import SettingsPage from "./pages/SettingsPage.vue";
import DiagnosticsPage from "./pages/DiagnosticsPage.vue";

export const router = createRouter({
  history: createWebHistory(),
  routes: [
    { path: "/", name: "overview", component: OverviewPage, meta: { title: "Overview" } },
    { path: "/chat", name: "chat", component: ChatPage, meta: { title: "Chat" } },
    { path: "/tools", name: "tools", component: ToolsPage, meta: { title: "Stream Tools" } },
    { path: "/hud", name: "hud", component: HudPage, meta: { title: "HUD Layout" } },
    { path: "/sessions", name: "sessions", component: SessionsPage, meta: { title: "Sessions" } },
    { path: "/commands", name: "commands", component: CommandsPage, meta: { title: "Commands" } },
    { path: "/settings", name: "settings", component: SettingsPage, meta: { title: "Settings" } },
    { path: "/diagnostics", name: "diagnostics", component: DiagnosticsPage, meta: { title: "Diagnostics" } },
  ],
});

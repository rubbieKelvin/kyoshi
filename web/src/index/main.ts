import { createApp } from "vue";
import App from "../dashboard/App.vue";
import { router } from "../dashboard/router";
import "../dashboard/style.css";

createApp(App).use(router).mount("#app");

const widgets = ["chat", "todo", "ticker", "pomodoro", "mascot"];
const base = location.origin;
document.body.style.cssText = "font: 15px system-ui; margin: 2rem; background: #111; color: #eee";
document.body.innerHTML =
  "<h1>Kyoshi overlays</h1><p>Add each as an OBS Browser Source:</p><ul>" +
  widgets.map((w) => `<li><code>${base}/overlay/${w}</code></li>`).join("") +
  "</ul>";

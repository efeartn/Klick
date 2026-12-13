const $ = selector => document.querySelector(selector);
const theme = $("#theme");
const shots = [...document.querySelectorAll("[data-shot]")];
const descriptions = {
  "app-dark": "Dark mode with Follow Cursor set to 100 clicks per second",
  "app-light": "Light mode showing speed, repeat, target and hotkey controls",
  sequence: "Five pairs of clicks alternating between two fixed targets",
  "mini-hud": "Compact Mini-HUD with live speed, status, Start and expand controls"
};

function showShot(name) {
  $("#preview").src = $("#full").href = "screenshots/" + name + ".png";
  $("#preview").alt = descriptions[name];
  shots.forEach(button => button.setAttribute("aria-pressed", button.dataset.shot === name));
}

function setTheme(light) {
  document.documentElement.classList.toggle("light", light);
  theme.title = light ? "Use dark theme" : "Use light theme";
  theme.setAttribute("aria-label", theme.title);
  if ($('[aria-pressed="true"]').dataset.shot.startsWith("app-")) {
    showShot(light ? "app-light" : "app-dark");
  }
}

let preference;
try { preference = localStorage.getItem("klick-theme"); } catch { /* Storage is optional. */ }
setTheme(preference ? preference === "light" : matchMedia("(prefers-color-scheme: light)").matches);
theme.hidden = $(".switch").hidden = false;
shots.forEach(button => button.onclick = () => showShot(button.dataset.shot));
theme.onclick = () => {
  const light = !document.documentElement.classList.contains("light");
  setTheme(light);
  try { localStorage.setItem("klick-theme", light ? "light" : "dark"); } catch { /* Private browsing */ }
};

function platform(ua, touch) {
  if (/Android|iPad|iPhone|iPod|CrOS|Mobile/i.test(ua)) return;
  if (/Macintosh/i.test(ua) && touch > 1) return;
  if (/Windows NT/i.test(ua)) return "Windows";
  if (/Macintosh/i.test(ua)) return "macOS";
  if (/Linux/i.test(ua)) return "Linux";
}

const os = platform(navigator.userAgent, navigator.maxTouchPoints);
if (os) {
  $("#download-main").href = $("#" + os.toLowerCase()).href;
  $("#download-main span").textContent = "Download for " + os;
  $("#secondary").href = "#download";
  $("#secondary").textContent = "All downloads";
}

const form = $("#builder");
const { interval, count, action } = form.elements;
form.hidden = false;
function previewRun() {
  const multiplier = action.value === "double" ? 2 : 1;
  const total = count.valueAsNumber * multiplier;
  const cps = 1000 * multiplier / interval.valueAsNumber;
  const [speed, unit] = cps >= 1 ? [cps, "s"] : cps >= 1 / 60 ? [cps * 60, "min"] : [cps * 3600, "hr"];
  const rate = Number(speed.toFixed(2));
  $("output").value = form.checkValidity()
    ? total.toLocaleString() + (total === 1 ? " click" : " clicks") + " · ~" + rate + (rate === 1 ? " click/" : " clicks/") + unit
    : "Enter whole numbers within the allowed range.";
}
form.oninput = previewRun;
previewRun();

form.onsubmit = event => {
  event.preventDefault();
  const profile = {
    speed_unit: "ms", speed_value: interval.valueAsNumber,
    repeat_mode: "fixed", repeat_count: count.valueAsNumber,
    click_type: action.value, button: "left", position_mode: "cursor", humanize: false
  };
  const file = new Blob([JSON.stringify(profile, null, 2)], { type: "application/json" });
  const link = document.createElement("a");
  link.href = URL.createObjectURL(file);
  link.download = "klick.json";
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
};

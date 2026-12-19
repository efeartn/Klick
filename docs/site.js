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
const { speed, unit, repeat, count, duration, button, action, humanize } = form.elements;
const countWrap = $("#countWrap");
const durationWrap = $("#durationWrap");
const copyBtn = $("#copyJson");
form.hidden = false;

function toIntervalMs(val, u) {
  let ms = u === "cps" ? 1000 / Math.min(Math.max(val, 0.0001), 1000) : u === "sec" ? val * 1000 : val;
  return Math.min(Math.max(ms, 1), 3600000);
}

function fmtDuration(secs) {
  if (secs < 60) return Number(secs.toFixed(1)) + " s";
  if (secs < 3600) return Number((secs / 60).toFixed(1)) + " min";
  return Number((secs / 3600).toFixed(2)) + " hr";
}

function buildProfile() {
  const base = {
    speed_unit: unit.value,
    speed_value: speed.valueAsNumber,
    repeat_mode: repeat.value,
    button: button.value,
    click_type: action.value,
    position_mode: "cursor",
    humanize: humanize.checked
  };
  if (repeat.value === "fixed") base.repeat_count = count.valueAsNumber;
  if (repeat.value === "timer") {
    base.duration_unit = "sec";
    base.duration_value = duration.valueAsNumber;
  }
  if (humanize.checked) {
    base.jitter_pct = 15;
    base.hold_min_ms = 18;
    base.hold_max_ms = 42;
    base.pos_jitter_px = 2;
  }
  return base;
}

function previewRun() {
  const mode = repeat.value;
  countWrap.hidden = mode !== "fixed";
  count.required = mode === "fixed";
  durationWrap.hidden = mode !== "timer";
  duration.required = mode === "timer";

  if (!form.checkValidity() || !(speed.valueAsNumber > 0)) {
    $("output").value = "Enter valid positive numbers within the allowed range.";
    return;
  }

  const multiplier = action.value === "double" ? 2 : 1;
  const intervalMs = toIntervalMs(speed.valueAsNumber, unit.value);
  const cps = (1000 * multiplier) / intervalMs;
  const [rateVal, rateUnit] = cps >= 1 ? [cps, "s"] : cps >= 1 / 60 ? [cps * 60, "min"] : [cps * 3600, "hr"];
  const rateFmt = rateVal >= 1000 ? Math.round(rateVal).toLocaleString() : Number(rateVal.toFixed(2)).toLocaleString();
  const rateText = "~" + rateFmt + (rateVal === 1 ? " click/" : " clicks/") + rateUnit;

  let summary = rateText;
  if (mode === "fixed") {
    const total = count.valueAsNumber * multiplier;
    const estSecs = (count.valueAsNumber * intervalMs) / 1000;
    summary = total.toLocaleString() + (total === 1 ? " click" : " clicks") + " · " + rateText + " · ~" + fmtDuration(estSecs);
  } else if (mode === "timer") {
    summary = "Timer " + fmtDuration(duration.valueAsNumber) + " · " + rateText;
  } else {
    summary = "Infinite · " + rateText;
  }
  $("output").value = summary;
}

form.oninput = previewRun;
form.onchange = previewRun;
previewRun();

form.onsubmit = event => {
  event.preventDefault();
  if (!form.checkValidity()) return;
  const file = new Blob([JSON.stringify(buildProfile(), null, 2)], { type: "application/json" });
  const link = document.createElement("a");
  link.href = URL.createObjectURL(file);
  link.download = "klick.json";
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
};

let copyTimer;
copyBtn.onclick = async () => {
  if (!form.checkValidity()) return;
  const json = JSON.stringify(buildProfile(), null, 2);
  try {
    await navigator.clipboard.writeText(json);
    copyBtn.textContent = "Copied!";
    clearTimeout(copyTimer);
    copyTimer = setTimeout(() => { copyBtn.textContent = "Copy JSON"; }, 1800);
  } catch {
    copyBtn.textContent = "Use Save";
    clearTimeout(copyTimer);
    copyTimer = setTimeout(() => { copyBtn.textContent = "Copy JSON"; }, 1800);
  }
};

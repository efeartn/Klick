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
  if ($('[data-shot][aria-pressed="true"]').dataset.shot.startsWith("app-")) {
    showShot(light ? "app-light" : "app-dark");
  }
}

let preference;
try { preference = localStorage.getItem("klick-theme"); } catch { /* Storage is optional. */ }
setTheme(preference ? preference === "light" : matchMedia("(prefers-color-scheme: light)").matches);
theme.hidden = $(".switch").hidden = false;
shots.forEach((button, idx) => {
  button.onclick = () => showShot(button.dataset.shot);
  button.onkeydown = event => {
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    event.preventDefault();
    const next = (idx + (event.key === "ArrowRight" ? 1 : -1) + shots.length) % shots.length;
    showShot(shots[next].dataset.shot);
    shots[next].focus();
  };
});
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
const { speed, unit, repeat, count, duration, durationUnit, button, action, humanize } = form.elements;
const speedRow = $("#speedRow");
const countWrap = $("#countWrap");
const durationWrap = $("#durationWrap");
const humanWrap = $("#humanWrap");
const copyBtn = $("#copyJson");
const jsonPreview = $("#jsonPreview");
const fixedOpt = repeat.querySelector('option[value="fixed"]');
form.hidden = false;

// Match the desktop editor's four decimal places and one-hour interval limit.
const speedRanges = {
  ms: [1, 3600000],
  sec: [0.001, 3600],
  min: [0.0001, 60],
  cps: [0.0003, 1000]
};
const durRanges = { sec: 86400, min: 1440, hr: 24 };
const durMult = { sec: 1, min: 60, hr: 3600 };

let prevUnit = unit.value;

function toIntervalMs(val, u) {
  if (u === "cps") return 1000 / val;
  return val * ({ ms: 1, sec: 1000, min: 60000 })[u];
}

function fromIntervalMs(ms, u) {
  const clamped = Math.min(Math.max(ms, 1), 3600000);
  const raw = u === "cps" ? 1000 / clamped : clamped / ({ ms: 1, sec: 1000, min: 60000 })[u];
  return Math.max(Math.round(raw * 10000), 1) / 10000;
}

function fmtDuration(secs) {
  if (secs < 1) return Number((secs * 1000).toFixed(2)) + " ms";
  if (secs < 60) return Number(secs.toFixed(1)) + " s";
  if (secs < 3600) return Number((secs / 60).toFixed(1)) + " min";
  return Number((secs / 3600).toFixed(2)) + " hr";
}

function buildProfile() {
  const isHold = action.value === "hold";
  const base = {
    speed_unit: unit.value,
    speed_value: isHold ? 10 : speed.valueAsNumber,
    repeat_mode: isHold && repeat.value === "fixed" ? "infinite" : repeat.value,
    button: button.value,
    click_type: action.value,
    position_mode: "cursor",
    humanize: !isHold && humanize.checked
  };
  if (base.repeat_mode === "fixed") base.repeat_count = count.valueAsNumber;
  if (base.repeat_mode === "timer") {
    base.duration_unit = durationUnit.value;
    base.duration_value = duration.valueAsNumber;
  }
  if (base.humanize) {
    base.jitter_pct = 15;
    base.hold_min_ms = 18;
    base.hold_max_ms = 42;
    base.pos_jitter_px = 2;
  }
  return base;
}

const presets = {
  five: () => {
    action.value = "single"; unit.value = "ms"; prevUnit = "ms"; speed.value = 500;
    repeat.value = "fixed"; count.value = 5; button.value = "left"; humanize.checked = false;
  },
  fast: () => {
    action.value = "single"; unit.value = "cps"; prevUnit = "cps"; speed.value = 500;
    repeat.value = "infinite"; button.value = "left"; humanize.checked = false;
  },
  human: () => {
    action.value = "single"; unit.value = "cps"; prevUnit = "cps"; speed.value = 12;
    repeat.value = "infinite"; button.value = "left"; humanize.checked = true;
  },
  hold: () => {
    action.value = "hold"; repeat.value = "timer"; durationUnit.value = "sec";
    duration.value = 10; button.value = "left"; humanize.checked = false;
  }
};

document.querySelectorAll("[data-preset]").forEach(btn => {
  btn.onclick = () => {
    presets[btn.dataset.preset]?.();
    previewRun();
  };
});

function previewRun(event) {
  if (event?.target === unit && unit.value !== prevUnit) {
    const cur = speed.valueAsNumber;
    if (Number.isFinite(cur) && cur > 0) {
      speed.value = fromIntervalMs(toIntervalMs(cur, prevUnit), unit.value);
    }
    prevUnit = unit.value;
  }

  const isHold = action.value === "hold";
  fixedOpt.disabled = isHold;
  if (isHold && repeat.value === "fixed") repeat.value = "infinite";
  const mode = repeat.value;

  speedRow.hidden = speed.disabled = unit.disabled = isHold;
  humanWrap.hidden = humanize.disabled = isHold;
  countWrap.hidden = count.disabled = isHold || mode !== "fixed";
  durationWrap.hidden = duration.disabled = durationUnit.disabled = mode !== "timer";

  const [min, max] = speedRanges[unit.value];
  speed.min = min;
  speed.max = max;
  speed.step = "0.0001";
  const durMax = durRanges[durationUnit.value];
  duration.max = durMax;

  if (!form.checkValidity()) {
    $("output").value = !isHold && !speed.validity.valid
      ? `Enter a speed from ${min} to ${max} ${unit.value} with up to four decimal places.`
      : mode === "fixed" ? "Enter a whole count from 1 to 10,000,000." : `Enter 0.1 to ${durMax.toLocaleString()} ${durationUnit.value}.`;
    jsonPreview.textContent = "// Fix validation errors above to preview JSON";
    return;
  }

  const profile = buildProfile();
  jsonPreview.textContent = JSON.stringify(profile, null, 2);

  if (isHold) {
    const durSecs = duration.valueAsNumber * durMult[durationUnit.value];
    $("output").value = mode === "timer"
      ? "Hold " + button.value + " button · " + fmtDuration(durSecs)
      : "Continuous press · holds until stopped";
    return;
  }

  const multiplier = action.value === "double" ? 2 : 1;
  const intervalMs = toIntervalMs(speed.valueAsNumber, unit.value);
  const cps = (1000 * multiplier) / intervalMs;
  const [rateVal, rateUnit] = cps >= 1 ? [cps, "s"] : cps >= 1 / 60 ? [cps * 60, "min"] : [cps * 3600, "hr"];
  const rateFmt = rateVal >= 1000 ? Math.round(rateVal).toLocaleString() : Number(rateVal.toFixed(2)).toLocaleString();
  const rateText = "~" + rateFmt + (rateFmt === "1" ? " click/" : " clicks/") + rateUnit;

  let summary = rateText;
  if (mode === "fixed") {
    const total = count.valueAsNumber * multiplier;
    // The worker starts immediately and only waits between actions.
    const pairGap = multiplier === 2 ? Math.min(intervalMs / 4, 8) : 0;
    const span = ((count.valueAsNumber - 1) * intervalMs + pairGap) / 1000;
    summary = total.toLocaleString() + (total === 1 ? " click" : " clicks") + " · " + rateText;
    if (span > 0) summary += " · ~" + fmtDuration(span);
  } else if (mode === "timer") {
    summary = "Timer " + fmtDuration(duration.valueAsNumber * durMult[durationUnit.value]) + " · " + rateText;
  } else {
    summary = "Infinite · " + rateText;
  }
  if (humanize.checked && intervalMs < 42 * multiplier) {
    summary += " · Humanizer holds may slow this rate.";
  }
  $("output").value = summary;
}

form.oninput = previewRun;
form.onchange = previewRun;
form.onreset = () => requestAnimationFrame(() => { prevUnit = "ms"; previewRun(); });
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
  if (!form.reportValidity()) return;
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

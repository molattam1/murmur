"use strict";

const byId = (id) => document.getElementById(id);
const number = new Intl.NumberFormat("en", { minimumFractionDigits: 1, maximumFractionDigits: 1 });
const percent = (fraction) => number.format(fraction * 100) + "%";
const formatMode = (mode) => mode.charAt(0).toUpperCase() + mode.slice(1);
const textExtensions = ["txt", "md"];
const mediaExtensions = ["jpg", "jpeg", "png", "webp", "wav", "mp3", "mp4", "webm"];
let report = null;
let attachments = [];
let model = null;
let busy = false;
let generation = 0;
let formEdited = false;
let tableView = false;

function element(tag, text, className) {
  const node = document.createElement(tag);
  if (text !== undefined) node.textContent = text;
  if (className) node.className = className;
  return node;
}

function svgElement(tag, attributes) {
  const node = document.createElementNS("http://www.w3.org/2000/svg", tag);
  Object.entries(attributes).forEach(([name, value]) => node.setAttribute(name, value));
  return node;
}

function appendList(target, items, ordered = false) {
  const list = element(ordered ? "ol" : "ul");
  for (const item of items) list.append(element("li", item));
  target.append(list);
}

function appendDetails(target, rows) {
  const list = element("dl");
  for (const [label, value] of rows) {
    list.append(element("dt", label), element("dd", value));
  }
  target.append(list);
}

async function fetchJson(url, options) {
  const response = await fetch(url, { cache: "no-store", ...options });
  let json;
  try {
    json = await response.json();
  } catch {
    throw new Error("The studio server returned an unreadable response (" + response.status + ").");
  }
  if (!response.ok) throw new Error(json.error || "The studio request failed (" + response.status + ").");
  return json;
}

function showError(message) {
  byId("form-error").textContent = message;
  byId("form-error").hidden = !message;
}

// The masthead is a deterministic drawing of a murmuration, independent of report data.
function drawFlock() {
  const canvas = byId("flock");
  const { width, height } = canvas.getBoundingClientRect();
  if (!width || !height) return;
  const scale = Math.min(window.devicePixelRatio || 1, 2);
  canvas.width = Math.round(width * scale);
  canvas.height = Math.round(height * scale);
  const context = canvas.getContext("2d");
  if (!context) return;
  context.scale(canvas.width / 540, canvas.height / 150);
  let seed = 619;
  function random() {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return seed / 4294967296;
  }
  function normal() { return random() + random() + random() - 1.5; }
  for (let bird = 0; bird < 2200; bird++) {
    const t = (random() * 0.68 + random() * 0.32);
    const envelope = Math.pow(Math.sin(t * Math.PI), 1.25);
    const offset = normal();
    const swirl = Math.sin(t * 9.4 - .45);
    const spine = 74 + swirl * 26 * envelope - 21 * t;
    const breadth = (7 + 33 * Math.pow(Math.sin(t * Math.PI * 1.9), 2)) * envelope;
    const x = 15 + 512 * t + normal() * 9 + offset * 17 * envelope;
    const y = spine + offset * breadth + Math.sin(t * 16 + offset * 1.6) * 11 * envelope;
    const span = .7 + random() * 2.0;
    const tilt = -.7 + .55 * Math.cos(t * 9.4) + normal() * .4;
    context.save();
    context.translate(x, y);
    context.rotate(tilt);
    context.fillStyle = random() > .87 ? "#a5555b" : "#48403e";
    context.globalAlpha = .46 + random() * .53;
    context.beginPath();
    context.moveTo(-span, -.35 * span);
    context.quadraticCurveTo(-.4 * span, -.45 * span, 0, .14 * span);
    context.quadraticCurveTo(.44 * span, -.6 * span, span, -.45 * span);
    context.lineTo(.38 * span, .08 * span);
    context.lineTo(0, .59 * span);
    context.lineTo(-.33 * span, .2 * span);
    context.closePath();
    context.fill();
    context.restore();
  }
}

function setTab(id, moveFocus = false) {
  for (const tab of document.querySelectorAll('[role="tab"]')) {
    const selected = tab.getAttribute("aria-controls") === id;
    tab.setAttribute("aria-selected", String(selected));
    tab.tabIndex = selected ? 0 : -1;
    byId(tab.getAttribute("aria-controls")).hidden = !selected;
    if (selected && moveFocus) tab.focus();
  }
  if (id === "overview") drawChart();
}

const tabs = [...document.querySelectorAll('[role="tab"]')];
tabs.forEach((tab, index) => {
  tab.addEventListener("click", () => setTab(tab.getAttribute("aria-controls")));
  tab.addEventListener("keydown", (event) => {
    const next = { ArrowRight: (index + 1) % tabs.length, ArrowLeft: (index + tabs.length - 1) % tabs.length, Home: 0, End: tabs.length - 1 }[event.key];
    if (next !== undefined) {
      event.preventDefault();
      setTab(tabs[next].getAttribute("aria-controls"), true);
    }
  });
});

function drawChart() {
  const plot = byId("plot");
  if (!report || !plot.clientWidth || tableView || byId("overview").hidden) return;
  const points = report.points;
  const width = plot.clientWidth;
  const height = window.innerWidth <= 460 ? 145 : 174;
  const left = 35;
  const right = width - 14;
  const top = 12;
  const bottom = height - 24;
  const ranged = report.mode === "hyperdynamic";
  const maximumShare = Math.max(...points.map((p) => Math.max(p.share, ranged ? p.high : 0)));
  const axisMax = Math.max(.25, Math.ceil(maximumShare * 4) / 4);
  const x = (i) => points.length === 1 ? (left + right) / 2 : left + i * (right - left) / (points.length - 1);
  const y = (v) => bottom - (bottom - top) * v / axisMax;
  const svg = svgElement("svg", { viewBox: "0 0 " + width + " " + height, role: "img", "aria-label": "Modeled choice share by period. Use the Table view for all values." });
  function label(xPos, yPos, value, align = "middle") {
    const node = svgElement("text", { x: xPos, y: yPos, "text-anchor": align, class: "chart-axis" });
    node.textContent = value;
    svg.append(node);
  }
  const ticks = axisMax === .25 || axisMax === .5 ? 5 : axisMax === .75 ? 3 : 4;
  for (let index = 0; index <= ticks; index++) {
    const at = axisMax * index / ticks;
    svg.append(svgElement("line", { x1: left, x2: right, y1: y(at), y2: y(at), class: "chart-grid" }));
    label(left - 6, y(at) + 4, Math.round(at * 100) + "%", "end");
  }
  points.forEach((p, i) => {
    if (i === 0 || i === points.length - 1 || (width > 360 ? (i + 1) % 3 === 0 : (i + 1) % 4 === 0)) {
      label(x(i), height - 4, String(p.period));
    }
  });
  const coords = (field) => points.map((p, i) => [x(i), y(p[field])].join(","));
  if (ranged) {
    const shape = coords("high").concat(coords("low").reverse()).join(" ");
    const pattern = svgElement("pattern", { id: "plot-hatch", patternUnits: "userSpaceOnUse", width: 6, height: 6 });
    pattern.append(svgElement("path", { d: "M-1 1l2-2M0 6l6-6M5 7l2-2", class: "chart-hatch" }));
    const defs = svgElement("defs", {});
    defs.append(pattern);
    svg.append(defs, svgElement("polygon", { points: shape, class: "chart-band" }), svgElement("polygon", { points: shape, fill: "url(#plot-hatch)" }));
  }
  if (points.length > 1) svg.append(svgElement("polyline", { points: coords("share").join(" "), class: "chart-path" }));
  else svg.append(svgElement("line", { x1: x(0), x2: x(0), y1: bottom, y2: y(points[0].share), class: "chart-guide" }));
  const guide = svgElement("line", { y1: top, y2: bottom, class: "chart-guide", visibility: "hidden" });
  svg.append(guide);
  points.forEach((p, i) => {
    svg.append(svgElement("circle", { cx: x(i), cy: y(p.share), r: i === points.length - 1 ? 4.7 : 2.8, class: "chart-dot" }));
  });
  const hoverWidth = (right - left) / Math.max(points.length - 1, 1);
  points.forEach((p, i) => {
    const start = Math.max(left - 4, x(i) - hoverWidth / 2);
    const end = Math.min(right + 4, x(i) + hoverWidth / 2);
    const hit = svgElement("rect", { x: start, y: top, width: end - start, height: bottom - top, class: "chart-hit" });
    const title = svgElement("title", {});
    title.textContent = "Period " + p.period + " · " + percent(p.share) + (ranged ? " (" + percent(p.low) + "–" + percent(p.high) + ")" : "");
    hit.append(title);
    hit.addEventListener("pointerenter", () => {
      guide.setAttribute("x1", x(i));
      guide.setAttribute("x2", x(i));
      guide.setAttribute("visibility", "visible");
      showMetric(p, false);
    });
    svg.append(hit);
  });
  svg.addEventListener("pointerleave", () => {
    guide.setAttribute("visibility", "hidden");
    showMetric(points.at(-1), true);
  });
  plot.replaceChildren(svg);
}

function showMetric(point, final) {
  byId("share").textContent = percent(point.share);
  byId("horizon").textContent = report.mode === "static" ? "at launch" : (final ? "at final period " : "at period ") + point.period;
}

function buildTable() {
  const ranged = report.mode === "hyperdynamic";
  const table = element("table");
  table.setAttribute("aria-label", "Modeled choice share by period");
  const head = table.createTHead().insertRow();
  const titles = ["Period", ranged ? "Mean share" : "Choice share"];
  if (ranged) titles.push("10th percentile", "90th percentile");
  for (const label of titles) {
    const header = element("th", label);
    header.scope = "col";
    head.append(header);
  }
  const body = table.createTBody();
  for (const p of report.points) {
    const row = body.insertRow();
    const values = [p.period, percent(p.share)];
    if (ranged) values.push(percent(p.low), percent(p.high));
    for (const value of values) row.insertCell().textContent = value;
  }
  byId("table-container").replaceChildren(table);
}

function setTableView(enabled) {
  tableView = enabled;
  const button = byId("toggle-table");
  button.setAttribute("aria-pressed", String(enabled));
  button.querySelector("span").textContent = enabled ? "Chart" : "Table";
  button.querySelector("use").setAttribute("href", enabled ? "#i-graph" : "#i-table");
  byId("plot").hidden = enabled;
  byId("plot-key").hidden = enabled;
  byId("table-container").hidden = !enabled;
  if (report) showMetric(report.points.at(-1), true);
  if (!enabled) drawChart();
}
byId("toggle-table").addEventListener("click", () => setTableView(!tableView));

function plotKey(className, name) {
  const key = element("span");
  key.append(element("i", undefined, className), document.createTextNode(name));
  return key;
}

function renderDetails() {
  const { profile, source } = report;
  const panel = byId("profile-details");
  panel.replaceChildren();
  const rows = [
    ["Audience", profile.audience],
    ["Proposed benefit", profile.benefit],
    ["Alternative", profile.alternative],
    ["Relative value", String(profile.relative_value)],
    ["Switching friction", String(profile.friction)],
    ["Mode and seed", formatMode(report.mode) + " · " + report.seed],
  ];
  if (source) {
    rows.push(["Profile source", source.model || "Built-in offline profile"]);
    if (source.attachments?.length) rows.push(["Attached material", source.attachments.join(", ")]);
    if (source.overrides?.value != null) rows.push(["Value override", source.initial_value + " → " + profile.relative_value]);
    if (source.overrides?.friction != null) rows.push(["Friction override", source.initial_friction + " → " + profile.friction]);
  }
  appendDetails(panel, rows);
  panel.append(element("h3", "Working assumptions"));
  appendList(panel, profile.assumptions || []);
  if (report.method) panel.append(element("h3", "Simulation method"), element("p", report.method));
  panel.append(element("h3", "Interpretation"), element("p", report.interpretation));
  panel.append(element("h3", "Segment weights"));
  appendDetails(panel, report.segments.map((s) => [s.name, percent(s.weight)]));
  const next = byId("next");
  next.replaceChildren(element("h3", "Test the assumptions"));
  appendList(next, report.next_steps, true);
}

function displayReport(data, example) {
  if (!data?.profile || !Array.isArray(data.points) || data.points.length === 0) throw new Error("The server returned an incomplete study.");
  report = data;
  byId("report-state").hidden = true;
  byId("report-content").hidden = false;
  byId("report").setAttribute("aria-busy", "false");
  byId("report-kind").textContent = (example ? "Example report" : "Study report") + "  ·  " + formatMode(data.mode);
  byId("report-title").textContent = data.profile.title;
  const key = byId("plot-key");
  key.replaceChildren(plotKey("key-line", data.mode === "hyperdynamic" ? "Mean choice share" : "Choice share"));
  if (data.mode === "hyperdynamic") {
    key.append(plotKey("key-band", "10th–90th percentile" + (data.paths ? " · " + data.paths + " paths" : "")));
  }
  const list = byId("segments");
  list.replaceChildren();
  for (const segment of data.segments) {
    const row = element("li");
    const progress = element("progress");
    progress.setAttribute("aria-hidden", "true");
    progress.value = segment.share;
    progress.max = 1;
    row.append(element("span", segment.name, "name"), progress, element("strong", percent(segment.share)));
    list.append(row);
  }
  renderDetails();
  buildTable();
  setTab("overview");
  setTableView(false);
  byId("announce").textContent = (example ? "Example report loaded. " : "Study complete. ") + data.profile.title;
}

async function loadExample() {
  const activeGeneration = generation;
  const state = byId("report-state");
  state.textContent = "Loading example study…";
  try {
    const { example_brief, ...data } = await fetchJson("/api/example");
    if (generation !== activeGeneration) return;
    if (example_brief && !formEdited) byId("brief").value = example_brief;
    displayReport(data, true);
  } catch (error) {
    if (generation !== activeGeneration) return;
    byId("report").setAttribute("aria-busy", "false");
    const retry = element("button", "Retry example", "secondary");
    retry.type = "button";
    retry.addEventListener("click", loadExample);
    state.replaceChildren(document.createTextNode("Couldn’t load the example. " + error.message), retry);
  }
}

function refreshSettingsNote() {
  const seed = byId("seed").value;
  byId("settings-note").textContent = (byId("ai").checked ? "AI · " : "") + (seed ? "Seed " + seed : "Set seed");
}

async function loadStatus() {
  try {
    const status = await fetchJson("/api/status");
    model = status.model;
    byId("ai").disabled = !model;
    byId("ai-hint").textContent = model
      ? "Your brief and attached files will go to the configured provider for " + model + "."
      : "Set MURMUR_API_BASE and MURMUR_MODEL on the server to enable AI and media input.";
  } catch {
    byId("ai-hint").textContent = "Couldn’t read the server’s model configuration. Reload to check again.";
  }
}

function renderFiles() {
  const list = byId("file-list");
  list.replaceChildren();
  attachments.forEach((file, index) => {
    const item = element("li");
    const remove = element("button", "Remove");
    remove.type = "button";
    remove.setAttribute("aria-label", "Remove " + file.name);
    remove.addEventListener("click", () => {
      attachments.splice(index, 1);
      formEdited = true;
      renderFiles();
      showError("");
      byId("pick-files").focus();
    });
    item.append(element("span", file.name), remove);
    list.append(item);
  });
}

const extension = (name) => name.split(".").pop().toLowerCase();

function checkFiles(files) {
  if (files.length > 4) throw new Error("Attach up to four files per study.");
  if (files.reduce((sum, file) => sum + file.size, 0) > 8 * 1024 * 1024) throw new Error("Choose files totaling 8 MiB or less.");
  const unknown = files.find((file) => ![...textExtensions, ...mediaExtensions].includes(extension(file.name)));
  if (unknown) throw new Error(unknown.name + " has an unsupported file type. Use TXT, MD, JPG, PNG, WEBP, WAV, MP3, MP4, or WEBM.");
}

byId("pick-files").addEventListener("click", () => byId("files").click());
byId("files").addEventListener("change", () => {
  const picked = [...byId("files").files];
  byId("files").value = "";
  try {
    const next = attachments.concat(picked);
    checkFiles(next);
    attachments = next;
    formEdited = true;
    renderFiles();
    showError("");
    if (attachments.some((f) => mediaExtensions.includes(extension(f.name))) && !byId("ai").checked) {
      byId("settings").open = true;
      showError(model ? "Enable AI in Run settings to interpret media files." : "Media files need a configured AI model. Use text files for an offline study.");
    }
  } catch (error) {
    showError(error.message);
  }
});

function encode(file) {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(new Error("Couldn’t read " + file.name + ". Choose the file again."));
    reader.onload = () => resolve({ name: file.name, data: reader.result.split(",")[1] });
    reader.readAsDataURL(file);
  });
}

const form = byId("study-form");
function replaceDraft(brief, mode, seed) {
  form.reset();
  formEdited = true;
  attachments = [];
  byId("brief").value = brief;
  form.elements.mode.value = mode;
  byId("seed").value = seed;
  byId("settings").open = false;
  renderFiles();
  showError("");
  refreshSettingsNote();
  if (report && byId("report-kind").textContent.startsWith("Study report")) {
    byId("report-kind").textContent = "Previous report  ·  " + formatMode(report.mode);
  }
  byId("brief").focus();
  byId("brief").setSelectionRange(0, 0);
}

byId("new-study").addEventListener("click", () => {
  replaceDraft("", "hyperdynamic", 42);
  byId("announce").textContent = "New brief ready.";
});
byId("edit-profile").addEventListener("click", () => {
  if (busy || !report) return;
  if (formEdited && !window.confirm("Replace your current draft, attachments, and settings with this report’s offline brief?")) return;
  const { profile } = report;
  const fields = [
    ["Title", profile.title], ["Audience", profile.audience], ["Benefit", profile.benefit],
    ["Alternative", profile.alternative], ["Relative value", profile.relative_value], ["Friction", profile.friction]
  ];
  const brief = fields.map(([label, value]) => label + ": " + String(value).replace(/\s+/gu, " ").trim()).join("\n");
  replaceDraft(brief, report.mode, report.seed);
  byId("announce").textContent = "Offline brief ready to edit. AI is off.";
});
form.addEventListener("invalid", (event) => {
  if (byId("settings").contains(event.target)) byId("settings").open = true;
}, true);
form.addEventListener("input", () => {
  formEdited = true;
  refreshSettingsNote();
  showError("");
});
form.addEventListener("submit", async (event) => {
  event.preventDefault();
  if (busy) return;
  showError("");
  let pending = false;
  try {
    const brief = byId("brief").value.trim();
    const ai = byId("ai").checked;
    if (!brief && attachments.length === 0) {
      byId("brief").focus();
      throw new Error("Describe your product idea or attach a file to start.");
    }
    const textBytes = new TextEncoder().encode(brief).length + attachments
      .filter((f) => textExtensions.includes(extension(f.name))).reduce((s, f) => s + f.size, 0);
    if (textBytes > 32768) throw new Error("Keep the brief and text attachments within 32 KiB combined.");
    if (!ai && attachments.some((f) => mediaExtensions.includes(extension(f.name)))) {
      byId("settings").open = true;
      throw new Error(model ? "Enable AI in Run settings to interpret media files." : "Media files need a configured AI model. Use text files for an offline study.");
    }
    const payload = { brief, ai, mode: form.elements.mode.value, seed: byId("seed").valueAsNumber };
    for (const field of ["value", "friction"]) {
      if (byId(field).value !== "") payload[field] = byId(field).valueAsNumber;
    }
    busy = pending = true;
    byId("new-study").disabled = true;
    byId("edit-profile").disabled = true;
    byId("input-fields").disabled = true;
    byId("report").setAttribute("aria-busy", "true");
    byId("run").querySelector("span").textContent = "Running study…";
    byId("announce").textContent = "Running study.";
    payload.attachments = await Promise.all(attachments.map(encode));
    const result = await fetchJson("/api/studies", {
      method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(payload)
    });
    generation++;
    displayReport(result, false);
    formEdited = false;
    byId("report-title").focus({ preventScroll: window.innerWidth > 760 });
  } catch (error) {
    showError(error.message);
  } finally {
    if (pending) {
      busy = false;
      byId("new-study").disabled = false;
      byId("edit-profile").disabled = false;
      byId("input-fields").disabled = false;
      byId("report").setAttribute("aria-busy", "false");
      byId("run").querySelector("span").textContent = "Run study";
    }
  }
});

byId("export").addEventListener("click", () => {
  if (!report) return;
  const url = URL.createObjectURL(new Blob([JSON.stringify(report, null, 2) + "\n"], { type: "application/json" }));
  const anchor = element("a");
  const stem = report.profile.title.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "").slice(0, 60);
  anchor.href = url;
  anchor.download = (stem || "murmur") + "-" + report.mode + ".json";
  document.body.append(anchor);
  anchor.click();
  anchor.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
});

byId("open-guide").addEventListener("click", () => byId("guide").showModal());
byId("close-guide").addEventListener("click", () => byId("guide").close());
byId("guide").addEventListener("click", (event) => {
  if (event.target !== byId("guide")) return;
  const rect = byId("guide").getBoundingClientRect();
  if (event.clientX < rect.left || event.clientX > rect.right || event.clientY < rect.top || event.clientY > rect.bottom) byId("guide").close();
});

new ResizeObserver(drawFlock).observe(byId("flock"));
new ResizeObserver(drawChart).observe(byId("plot"));
document.fonts.ready.then(drawChart);
loadExample();
loadStatus();

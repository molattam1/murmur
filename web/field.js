"use strict";

const byId = (id) => document.getElementById(id);
const form = byId("design-form");
const tabs = [...document.querySelectorAll('[role="tab"]')];
const mib = 1024 * 1024;
const percent = new Intl.NumberFormat(undefined, { style: "percent", maximumFractionDigits: 1 });
let design = null;
let questionnaire = null;
let report = null;
let busy = false;
let edited = false;

function node(tag, text) {
  const item = document.createElement(tag);
  if (text !== undefined) item.textContent = text;
  return item;
}

function label(text, name, attributes = {}) {
  const wrapper = node("label", text);
  const input = node(attributes.rows ? "textarea" : "input");
  input.required = true;
  input.name = name;
  Object.assign(input, attributes);
  wrapper.append(input);
  return wrapper;
}

for (const [i, name] of ["Offer A", "Offer B"].entries()) {
  const fields = node("fieldset");
  fields.append(node("legend", name), label("Offer name", "name" + i), label("Description", "description" + i, { rows: 3 }));
  const prices = node("div");
  prices.className = "prices";
  for (const [key, title] of [["low", "Low price"], ["high", "High price"]]) {
    prices.append(label(title, key + i, { type: "number", min: "0.01", max: "1000000", step: "0.01" }));
  }
  fields.append(prices);
  byId("offers").append(fields);
}

function activate(tab, focus) {
  tabs.forEach((candidate) => {
    const selected = candidate === tab;
    candidate.setAttribute("aria-selected", String(selected));
    candidate.tabIndex = selected ? 0 : -1;
    byId(candidate.getAttribute("aria-controls")).hidden = !selected;
  });
  if (focus) tab.focus();
}

tabs.forEach((tab, i) => {
  tab.addEventListener("click", () => activate(tab, false));
  tab.addEventListener("keydown", (event) => {
    const steps = { ArrowRight: (i + 1) % tabs.length, ArrowLeft: (i + tabs.length - 1) % tabs.length, Home: 0, End: tabs.length - 1 };
    if (event.key in steps) {
      event.preventDefault();
      activate(tabs[steps[event.key]], true);
    }
  });
});

function message(text, isError = false) {
  const error = byId("error");
  error.hidden = !isError;
  error.textContent = isError ? text : "";
  byId("notice").textContent = isError ? "" : text;
  if (isError) error.scrollIntoView({ block: "nearest" });
}

async function post(path, data, asText = false) {
  if (new Blob([data]).size > 12 * mib) throw Error("This request exceeds the studio’s 12 MiB limit. Use the CLI for larger collections.");
  const res = await fetch("/api/field/" + path, { method: "POST", headers: { "Content-Type": "application/json" }, body: data });
  if (!res.ok) {
    const problem = await res.json().catch(() => ({}));
    throw Error(problem.error || "The studio could not process this request (" + res.status + ").");
  }
  return asText ? res.text() : res.json();
}

async function reading(file, max) {
  if (file.size > max) throw Error(file.name + " exceeds the " + (max >= mib ? max / mib + " MiB" : max / 1024 + " KiB") + " file limit.");
  const contents = await file.text();
  try { JSON.parse(contents); }
  catch { throw Error("Could not read valid JSON from " + file.name + "."); }
  // Preserve raw keys so the Rust validator can detect duplicate answers.
  return contents;
}

function download(name, content, type) {
  const url = URL.createObjectURL(new Blob([content], { type }));
  const link = node("a");
  link.href = url;
  link.download = name;
  document.body.append(link);
  link.click();
  link.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

async function work(action) {
  if (busy) return;
  busy = true;
  message("");
  const controls = [...document.querySelectorAll("button, input, textarea")];
  controls.forEach((control) => { control.disabled = true; });
  try { await action(); }
  catch (err) { message(err.message || "The request could not finish.", true); }
  finally {
    controls.forEach((control) => { control.disabled = false; });
    busy = false;
  }
}

function brief() {
  const val = (key) => form.elements.namedItem(key).value.trim();
  const offers = [0, 1].map((i) => ({
    name: val("name" + i), description: val("description" + i),
    low: Number(val("low" + i)), high: Number(val("high" + i)),
  }));
  return { title: val("title"), audience: val("audience"), question: val("question"), currency: val("currency").toUpperCase(), offers };
}

function resetReport() {
  report = null;
  byId("results").replaceChildren(node("p", "Add the study design and responses to see how participants chose."));
  byId("export-report").hidden = true;
}

function clearDesign() {
  design = null;
  questionnaire = null;
  byId("download-actions").hidden = true;
  byId("active-study").textContent = "Open the design that produced the questionnaire.";
  byId("preview").replaceChildren(node("p", "Prepare a questionnaire or open a study design to preview its choices."));
  byId("responses").value = "";
  resetReport();
}

form.addEventListener("input", () => {
  edited = true;
  if (design) clearDesign();
  message("");
});

function preview(spec) {
  const root = byId("preview");
  root.replaceChildren(node("h3", spec.title), node("p", spec.question), node("p", spec.audience));
  spec.tasks.forEach((task, i) => {
    const details = node("details");
    details.className = "task-sheet";
    details.open = i === 0;
    details.append(node("summary", "Choice " + (i + 1) + " of " + spec.tasks.length));
    const list = node("ul");
    task.options.forEach((option) => {
      const li = node("li");
      li.append(node("span", option.label));
      if (option.description) li.append(document.createTextNode(" · " + option.description));
      list.append(li);
    });
    details.append(list);
    root.append(details);
  });
}

async function useDesign(contents) {
  const html = await post("ballot", contents, true);
  design = JSON.parse(contents);
  questionnaire = html;
  preview(design);
  byId("active-study").textContent = "Current study · " + design.title;
  byId("download-actions").hidden = false;
}

form.addEventListener("submit", async (event) => {
  event.preventDefault();
  await work(async () => {
    clearDesign();
    const spec = await post("design", JSON.stringify(brief()));
    await useDesign(JSON.stringify(spec));
    activate(byId("tab-ballot"), false);
    message("Questionnaire and study design are ready to download.");
  });
  if (design) byId("save-ballot").focus();
});

for (const id of ["analysis-design", "ballot-design"]) {
  const input = byId(id);
  input.addEventListener("change", async () => {
    const file = input.files[0];
    if (!file) return;
    await work(async () => {
      clearDesign();
      await useDesign(await reading(file, 2 * mib));
      message("Opened " + design.title + ".");
    });
    input.value = "";
  });
}

byId("save-ballot").addEventListener("click", () => {
  if (questionnaire) download("buyer-questionnaire.html", questionnaire, "text/html");
});
byId("save-design").addEventListener("click", () => {
  if (design) download("study-design.json", JSON.stringify(design, null, 2), "application/json");
});
byId("export-report").addEventListener("click", () => {
  if (report) download("buyer-study-results.json", JSON.stringify(report, null, 2), "application/json");
});
byId("responses").addEventListener("change", () => { resetReport(); message(""); });

function table(headings, rows, caption) {
  const wrapper = node("div");
  wrapper.className = "score-wrap";
  const grid = node("table");
  grid.append(node("caption", caption));
  const thead = grid.createTHead().insertRow();
  headings.forEach((head) => {
    const th = node("th", head);
    th.scope = "col";
    thead.append(th);
  });
  const body = grid.createTBody();
  for (const row of rows) {
    const tr = body.insertRow();
    row.forEach((entry, i) => {
      if (i === 0) {
        const th = node("th", entry);
        th.scope = "row";
        tr.append(th);
      } else {
        tr.insertCell().textContent = entry;
      }
    });
  }
  wrapper.append(grid);
  return wrapper;
}

function renderResults(result) {
  const output = byId("results");
  const counts = node("div");
  counts.className = "field-counts";
  for (const [value, title] of [[result.participant_count, "Participants"], [result.choice_count, "Choices"]]) {
    const count = node("div");
    count.append(node("strong", String(value)), node("span", title));
    counts.append(count);
  }
  output.replaceChildren(node("h3", result.title), counts);
  if (result.price_effects.length) {
    const rows = [];
    const change = new Intl.NumberFormat(undefined, { maximumFractionDigits: 1, signDisplay: "exceptZero" });
    for (const offer of result.price_effects) {
      const chosen = (price, count, share) =>
        offer.currency + " " + price.toFixed(2) + "\n" + percent.format(share) + " (" + count + "/" + offer.comparisons_per_price + ")";
      rows.push([offer.label, chosen(offer.low_price, offer.low_count, offer.low_share), chosen(offer.high_price, offer.high_count, offer.high_share), change.format(offer.change_pp) + " pp"]);
    }
    const comparison = table(["Offer", "Lower price", "Higher price", "Change"], rows, "Price and share chosen in this sample");
    comparison.classList.add("price-summary");
    output.append(node("h4", "How choices changed with price"),
      node("p", "Each participant saw each offer twice at its lower price and twice at its higher price, once at each competing price. Shares count choices of that offer out of all times it appeared at that price."),
      comparison, node("p", "Change is the higher-price share minus the lower-price share, in percentage points (pp)."));
  }
  const tasks = new Map(design.tasks.map((task) => [task.id, task]));
  const validation = result.validation;
  const predicted = new Map((validation?.tasks || []).map((task) => [task.task_id, task.options]));
  if (validation) {
    output.append(node("h4", "Prediction on held-out participants"), node("p", validation.train_participants + " trained the model, " + validation.validation_participants + " selected its settings and " + validation.test_participants + " were held out for scoring."));
    const rows = [["Fitted choice model", validation.conditional_logit], ["Historical share", validation.historical_share], ["Equal shares", validation.uniform]].map(([name, score]) => [name, score.share_mae_pp.toFixed(1), score.log_loss.toFixed(3)]);
    output.append(table(["Method", "Share error (pp)", "Log loss"], rows, "Held-out comparison"), node("p", "Lower is better for both measures. Share error is in percentage points."));
    if (!validation.converged) output.append(node("p", "The fit did not converge. Interpret model estimates cautiously."));
  }
  if (result.status === "insufficient_participants") output.append(node("p", "The study needs ten participants before it can score predictions."));
  if (result.status === "confounded_features") output.append(node("p", "Some features vary together, so the model cannot estimate their separate effects."));
  output.append(node("h4", "Choices by task"));
  result.observed_tasks.forEach((task, i) => {
    const record = node("details");
    record.className = "task-sheet";
    record.open = i === 0;
    record.append(node("summary", "Choice " + (i + 1) + " · " + task.task_id));
    const descriptions = new Map(tasks.get(task.task_id).options.map((card) => [card.id, card.description]));
    const display = (o) => o.label + (descriptions.get(o.id) ? " · " + descriptions.get(o.id) : "");
    record.append(table(["Option", "Count", "Share"], task.options.map((o) => [display(o), o.count, percent.format(o.share)]), "All returned responses"));
    if (predicted.has(task.task_id)) {
      record.append(table(["Option", "Observed", "Predicted"], predicted.get(task.task_id).map((o) => [display(o), percent.format(o.observed_share), percent.format(o.predicted_share)]), "Held-out participants"));
    }
    output.append(record);
  });
  if (result.limitations.length) {
    const limits = node("ul");
    limits.className = "limits";
    result.limitations.forEach((line) => limits.append(node("li", line)));
    output.append(node("h4", "What this study can establish"), limits);
  }
  byId("export-report").hidden = false;
}

byId("analyze").addEventListener("click", async () => {
  await work(async () => {
    resetReport();
    if (!design) throw Error("Open the matching study design first.");
    const files = [...byId("responses").files];
    if (files.length === 0) throw Error("Select at least one returned response file.");
    if (files.length > 5000) throw Error("Select up to 5,000 responses per analysis.");
    if (files.reduce((sum, f) => sum + f.size, 0) > 12 * mib) throw Error("Use the CLI to analyze more than 12 MiB of response files.");
    const responses = [];
    for (const file of files) responses.push(await reading(file, 16 * 1024));
    const data = '{"design":' + JSON.stringify(design) + ',"responses":[' + responses.join(",") + ']}';
    const result = await post("analyze", data);
    renderResults(result);
    report = result;
    message("Analyzed " + result.participant_count + " returned responses.");
  });
  if (report) byId("results-heading").focus();
});

async function loadExample() {
  try {
    const res = await fetch("/api/field/example");
    if (!res.ok) throw Error();
    const example = await res.json();
    if (edited) return;
    for (const key of ["title", "audience", "question", "currency"]) form.elements.namedItem(key).value = example[key];
    example.offers.forEach((offer, i) => {
      for (const key of ["name", "description", "low", "high"]) form.elements.namedItem(key + i).value = offer[key];
    });
  } catch {
    if (!edited) message("The starter brief could not load. You can enter your own offers.", true);
  }
}
loadExample();

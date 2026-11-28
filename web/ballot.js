"use strict";
(() => {
  const byId = (id) => document.getElementById(id);
  const study = JSON.parse(byId("study").textContent);
  document.title = study.title + " · Murmur choice study";
  byId("title").textContent = study.title;
  byId("audience").textContent = study.audience;

  if (!globalThis.crypto?.getRandomValues) {
    byId("error").hidden = false;
    byId("error").textContent = "Open the questionnaire in a browser that can generate a private response ID.";
    return;
  }

  // Rejection sampling keeps all Fisher–Yates positions equiprobable.
  function randomBelow(bound) {
    const limit = 2 ** 32 - (2 ** 32 % bound);
    const word = new Uint32Array(1);
    do { crypto.getRandomValues(word); } while (word[0] >= limit);
    return word[0] % bound;
  }

  function shuffled(items) {
    const copy = items.slice();
    for (let i = copy.length - 1; i > 0; i--) {
      const j = randomBelow(i + 1);
      [copy[i], copy[j]] = [copy[j], copy[i]];
    }
    return copy;
  }

  function responseId() {
    // getRandomValues also works for a static site served over plain HTTP.
    const bytes = crypto.getRandomValues(new Uint8Array(16));
    bytes[6] = (bytes[6] & 15) | 64;
    bytes[8] = (bytes[8] & 63) | 128;
    const hex = Array.from(bytes, byte => byte.toString(16).padStart(2, "0")).join("");
    return [hex.slice(0, 8), hex.slice(8, 12), hex.slice(12, 16), hex.slice(16, 20), hex.slice(20)].join("-");
  }

  const tasks = shuffled(study.tasks).map(task => ({
    id: task.id,
    options: shuffled(task.options.filter(o => o.id !== "none")).concat(task.options.filter(o => o.id === "none"))
  }));
  const choices = new Map();
  const participantId = responseId();
  let index = 0;
  let editing = false;

  function show(id) {
    for (const other of ["intro", "form", "review"]) byId(other).hidden = other !== id;
  }

  function showTask(i, edit = false) {
    index = i;
    editing = edit;
    const task = tasks[i];
    byId("position").textContent = "Choice " + (i + 1) + " of " + tasks.length;
    byId("question").textContent = study.question;
    byId("question").setAttribute("aria-describedby", "position");
    const options = byId("options");
    options.replaceChildren();
    for (const option of task.options) {
      const row = document.createElement("label");
      row.className = "option";
      const radio = document.createElement("input");
      radio.type = "radio";
      radio.name = "choice";
      radio.value = option.id;
      radio.required = true;
      radio.checked = choices.get(task.id) === option.id;
      const content = document.createElement("span");
      const title = document.createElement("strong");
      title.textContent = option.label;
      const description = document.createElement("small");
      description.textContent = option.description;
      content.append(title, description);
      row.append(radio, content);
      options.append(row);
    }
    byId("back").textContent = editing ? "Cancel change" : "Back";
    byId("next").textContent = editing ? "Save choice" : i === tasks.length - 1 ? "Review answers" : "Continue";
    show("form");
    byId("question").focus();
  }

  function showReview() {
    const answers = byId("answers");
    answers.replaceChildren();
    tasks.forEach((task, i) => {
      const option = task.options.find(o => o.id === choices.get(task.id));
      const item = document.createElement("li");
      const row = document.createElement("div");
      row.className = "summary-row";
      const content = document.createElement("div");
      const label = document.createElement("strong");
      label.textContent = option.label;
      const detail = document.createElement("span");
      detail.className = "summary-detail";
      detail.textContent = option.description;
      content.append(label, detail);
      const edit = document.createElement("button");
      edit.type = "button";
      edit.className = "quiet";
      edit.textContent = "Change";
      edit.setAttribute("aria-label", "Change choice " + (i + 1));
      edit.addEventListener("click", () => showTask(i, true));
      row.append(content, edit);
      item.append(row);
      answers.append(item);
    });
    byId("status").textContent = "";
    show("review");
    byId("review-title").focus();
  }

  byId("instructions").textContent = "You’ll see " + tasks.length + (tasks.length === 1 ? " comparison." : " comparisons.") +
    " Choose the option you would take each time, including the option to decline.";
  show("intro");
  byId("start").addEventListener("click", () => showTask(0));
  byId("form").addEventListener("submit", event => {
    event.preventDefault();
    const selected = byId("options").querySelector("input:checked");
    if (!selected) return;
    choices.set(tasks[index].id, selected.value);
    if (editing || index === tasks.length - 1) showReview();
    else showTask(index + 1);
  });
  byId("back").addEventListener("click", () => {
    if (editing) showReview();
    else if (index > 0) showTask(index - 1);
    else {
      show("intro");
      byId("start").focus();
    }
  });
  byId("download").addEventListener("click", () => {
    const file = {
      schema_version: 1, design_id: study.design_id,
      participant_id: participantId, choices: Object.fromEntries(choices)
    };
    const blob = new Blob([JSON.stringify(file, null, 2) + "\n"], { type: "application/json" });
    const link = document.createElement("a");
    link.href = URL.createObjectURL(blob);
    link.download = "murmur-response-" + participantId + ".json";
    document.body.append(link);
    link.click();
    link.remove();
    setTimeout(() => URL.revokeObjectURL(link.href), 15000);
    byId("status").textContent = "Return the downloaded file to the person who invited you. You can download another copy while this tab is open.";
  });
})();

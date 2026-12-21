const form = document.querySelector("form");
const statusLine = document.querySelector("output");
const scenario = document.querySelector("h1").dataset.scenario;
const product =
  scenario === "utility" ? "Utility" : scenario === "gain" ? "Gain" : "Score";
const messages = {
  start:
    "Keep this screen private. Start the app and check for the isolated test profile.",
  hold:
    scenario === "gain"
      ? "Once Gain 1.0.0 is installed, offer the update."
      : scenario === "recovery"
        ? "The first Score download will stop. After Retry installs version 1, offer the update."
        : "After they install " +
          product +
          " and close its dialog, offer the update.",
  clear:
    "Wait for Update on Gain. Let them try it. Release the host when Downloads shows the delay.",
  save:
    scenario === "gain"
      ? "Let them retry. Save your checks before quitting the app."
      : scenario === "recovery"
        ? "The first update fails verification. After Retry succeeds, ask them to restore version 1."
        : "Ask them to update " + product + " and then uninstall it.",
  done: "Saved locally. Close this tab and quit the launcher.",
};
async function send(action) {
  const button = document.getElementById(action);
  if (button) button.disabled = true;
  try {
    const response = await fetch(location.href, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        action,
        data:
          action === "save"
            ? Object.fromEntries(new FormData(form))
            : undefined,
      }),
    });
    if (!response.ok) throw Error();
    const next = await response.text();
    document.querySelector("nav").hidden = next !== "start";
    for (const b of document.querySelectorAll("button"))
      b.disabled =
        b.id === "save"
          ? !["hold", "clear", "save"].includes(next)
          : b.id !== next;
    statusLine.textContent = messages[next];
    if (next === "done") {
      form.reset();
      form.hidden = true;
    }
  } catch {
    if (button) button.disabled = false;
    statusLine.textContent =
      action === "save"
        ? "Mark at least one check Yes or No. If saving still fails, keep this tab open."
        : action === "hold"
          ? "Wait until " + product + " 1.0.0 is installed, then try again."
          : "Control unavailable. Check the launcher and try again.";
  }
}
for (const id of ["start", "hold", "clear"])
  document.getElementById(id).onclick = () => send(id);
form.onsubmit = (e) => {
  e.preventDefault();
  send("save");
};
send("status");

const form = document.querySelector("form");
const statusLine = document.querySelector("output");
const messages = {
  start:
    "Keep this screen private. Start the app and check for the isolated test profile.",
  hold: "Once Gain 1.0.0 is installed, offer the update.",
  clear:
    "Wait for Update on Gain. Let them try it. Release the host when Downloads shows the delay.",
  save: "Let them retry. Save your checks before quitting the app.",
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
          ? "Wait until Gain 1.0.0 is installed, then try again."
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

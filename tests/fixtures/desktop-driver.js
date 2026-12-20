// Embedded only in the desktop-test binary. Exercise rendered controls without
// exposing test IPC, filesystem access, or a configurable script to the client.
window.addEventListener("DOMContentLoaded", async () => {
  const phase = window.mgPhase;
  const button = (label, parent = document) =>
    [...parent.querySelectorAll("button:not(:disabled)")].find(
      (b) => b.textContent.trim() === label,
    );
  const wait = async (label, get, timeout = 30000) => {
    const deadline = Date.now() + timeout;
    for (;;) {
      const result = get();
      if (result) return result;
      if (Date.now() > deadline)
        throw Error(
          label +
            " " +
            (document.querySelector("[role=alert]")?.textContent ||
              document.querySelector("[role=status]")?.textContent ||
              "timeout"),
        );
      await new Promise((resolve) => setTimeout(resolve, 40));
    }
  };
  const click = async (label, scope = () => document) =>
    (await wait(label, () => scope() && button(label, scope()))).click();
  const row = (name = "Score") =>
    document.querySelector('.downloads section[aria-label="' + name + '"]');
  const install = async () => {
    await click("Install");
    await click("Confirm install");
    await wait("active", () => document.querySelector(".downloads progress"));
  };
  try {
    if (phase === "seed" || phase === "warm") {
      if (phase === "seed")
        await wait("seed", () => button("Catalog verified"));
      await wait(
        "100 cards",
        () => document.querySelectorAll("button.tile").length === 99,
      );
      await click("profile-0");
      await wait(
        "local details",
        () =>
          button("Back") &&
          document.querySelector("h1")?.textContent === "profile-0",
      );
      if (phase === "warm") {
        // Measure interaction immediately, but allow the asynchronous subscription
        // and refresh to reach the stalled server before closing the WebView.
        document.title = "MGTEST READY warm";
        await new Promise((resolve) => setTimeout(resolve, 750));
      }
      document.title = "MGTEST PASS " + phase;
      return;
    }
    await wait("catalog", () => button("Catalog verified"));
    if (phase === "review" || phase === "review-small") {
      const shot = async (name) => {
        await document.fonts.ready;
        await new Promise((resolve) => setTimeout(resolve, 300));
        if (document.documentElement.scrollWidth > innerWidth + 1)
          throw Error(name + " horizontal overflow at " + innerWidth);
        if (
          ["offline", "failed", "recovery"].includes(name) &&
          document.querySelector("[role=alert]")
        )
          throw Error("Duplicate alert " + name);
        if (
          name === "discover" &&
          [...document.querySelectorAll("button.tile")].some(
            (el) => el.getBoundingClientRect().bottom > innerHeight,
          )
        )
          throw Error("Tiles clipped");
        const dlg = document.querySelector("dialog");
        if (dlg && dlg.scrollWidth > dlg.clientWidth + 1)
          throw Error("dialog overflow");
        window.mgCaptured = false;
        document.title = "MGTEST SHOT " + name;
        await wait("capture " + name, () => window.mgCaptured);
        await new Promise((resolve) => setTimeout(resolve, 350));
      };
      await shot("discover");
      await click("Library");
      await shot("library");
      await click("Discover");
      (
        await wait("Gain", () =>
          [...document.querySelectorAll("button.tile")].find(
            (b) => b.querySelector("strong")?.textContent === "Gain",
          ),
        )
      ).click();
      await wait("parts", () => document.querySelector(".parts"));
      document.querySelector(".parts").scrollIntoView();
      await shot("components");
      const trigger = button("Install");
      trigger.focus();
      trigger.click();
      const dlg = await wait("preview", () =>
        document.querySelector("dialog[open]"),
      );
      if (
        !dlg.textContent.includes("No administrator access") ||
        !dlg.textContent.includes("Gain.vst3")
      )
        throw Error("missing scope");
      if (document.activeElement !== button("Cancel", dlg))
        throw Error("unsafe default focus");
      if (getComputedStyle(document.activeElement).outlineStyle === "none")
        throw Error("Missing Cancel outline");
      if (dlg.scrollHeight > dlg.clientHeight + 1 || dlg.scrollTop > 0)
        throw Error("install preview clipped");
      if (dlg.textContent.includes("mg-desktop-"))
        throw Error("private path in preview");
      await shot("install");
      await click("Cancel");
      await wait("restore focus", () => document.activeElement === trigger);
      await click("Settings");
      scrollTo(0, 0);
      await shot("settings");
      await click("Check launcher");
      const offer = await wait("offer", () =>
        button("Simulate update to 0.2.0"),
      );
      offer.scrollIntoView();
      await shot("update");
      await click("Discover");
      await click("Score");
      await install();
      await click("Downloads");
      scrollTo(0, 0);
      await wait(
        "progress",
        () => row()?.querySelector("progress")?.position > 0.12,
      );
      await shot("active");
      await click("Pause", () => row());
      await wait("paused", () => row()?.textContent.includes("paused"));
      await shot("downloads");
      await click("Cancel", () => row());
      await wait("cancelled", () => row()?.textContent.includes("cancelled"));
      const product = (id) => () =>
        document.querySelector('[data-product="fixture-' + id + '"]');
      const operation = (phase) =>
        document.querySelector('.downloads [data-phase="' + phase + '"]');
      await click("Library");
      await click("Install", product("utility"));
      await click("Confirm install");
      await click("Downloads");
      await wait("failed", () => operation("failed"));
      await shot("failed");
      await click("Retry", () => operation("failed"));
      await wait(
        "utility ready",
        () => row("Utility")?.dataset.phase === "complete",
      );
      await click("Library");
      await click("Install", product("score"));
      await click("Confirm install");
      await wait("Score ready", () => button("Play", product("score")()));
      await click("Choose parts", product("gain"));
      await click("Install");
      await click("Confirm install");
      await wait("Gain ready", () => button("Manage"));
      await click("Library");
      scrollTo(0, 0);
      await shot("installed");
      await click("Settings");
      document.querySelector(".settings summary").click();
      const folder = await wait("open folder", () => button("Open folder"));
      folder.scrollIntoView({ block: "center" });
      folder.click();
      await shot("locations");
      if (document.querySelector("[role=alert]"))
        throw Error("Folder lookup failed");
      await click("Library");
      scrollTo(0, 0);
      await click("Catalog verified");
      await wait("new version", () => button("Update", product("score")()));
      if (
        !button("Play", product("score")()) ||
        !button("Launch", product("utility")())
      )
        throw Error("Missing launch action");
      await shot("updates");
      await click("Update all");
      await wait("all previews", () => button("Confirm updates"));
      if (
        document.activeElement !== button("Cancel") ||
        document.querySelectorAll(".batch-items>div").length !== 3
      )
        throw Error("Incomplete batch");
      const batch = document.querySelector("dialog");
      if (
        batch.scrollHeight > batch.clientHeight + 1 ||
        batch.textContent.includes("mg-desktop-")
      )
        throw Error("Batch layout or path");
      await shot("batch");
      await click("Cancel");
      await click("Update", product("score"));
      await click("Confirm update");
      await click("Downloads");
      const recovering = () =>
        operation("recovering") || operation("committed");
      (await wait("recovery", recovering)).scrollIntoView({ block: "center" });
      await shot("recovery");
      await click("Retry", recovering);
      await wait("reconciled", () => !recovering());
      (await wait("restored", () => operation("failed"))).scrollIntoView({
        block: "center",
      });
      if (
        !operation("failed").textContent.includes(
          "Previous version restored",
        ) ||
        operation("failed").querySelector("progress")
      )
        throw Error("Missing rollback guidance");
      await shot("recovered");
      await click("Dismiss", () => operation("failed"));
      await wait("dismissed", () => !operation("failed"));
      document.querySelector(".history summary").click();
      if (
        document
          .querySelector(".history")
          .textContent.includes("Retry to start")
      )
        throw Error("Stale retry instruction");
      await shot("history");
      await click("Library");
      scrollTo(0, 0);
      await click("Catalog verified");
      await wait("offline", () =>
        document.querySelector(".offline")?.textContent.includes("Offline"),
      );
      if (button("Update all") || button("Update"))
        throw Error("Offline update");
      await shot("offline");
      await click("Retry");
      await click("Update all");
      await click("Confirm updates");
      await wait(
        "batch applied",
        () =>
          [...document.querySelectorAll(".row .availability")].filter(
            (el) =>
              el.dataset.state === "installed" &&
              el.textContent.includes("2.0.0"),
          ).length === 3,
      );
      await shot("updated");
    } else if (phase === "pause" || phase === "small") {
      await click("Score");
      await install();
      if (phase === "small") {
        await wait("installed", () => button("Play"));
      } else {
        await click("Back");
        (
          await wait("utility", () =>
            [...document.querySelectorAll("button.tile")].find(
              (b) => b.querySelector("strong")?.textContent === "Utility",
            ),
          )
        ).click();
        await install();
        await click("Downloads");
        await wait("both running", () =>
          ["Score", "Utility"].every(
            (name) => row(name)?.querySelector("progress")?.value > 0,
          ),
        );
        await click("Cancel", () => row("Utility"));
        await wait("cancelled", () =>
          row("Utility")?.textContent.includes("cancelled"),
        );
        await wait(
          "over 32 MiB",
          () => row()?.querySelector("progress")?.value > 40 * 2 ** 20,
        );
        await click("Pause", () => row());
        await wait("paused", () => row()?.textContent.includes("paused"));
      }
    } else if (phase === "interrupt" || phase === "retry") {
      await click("Downloads");
      await click("Resume", () => row());
      if (phase === "interrupt") {
        await wait(
          "second part",
          () => row()?.querySelector("progress")?.value > 1.1 * 2 ** 30,
          180000,
        );
      } else {
        await wait(
          "corruption rejected",
          () => row()?.textContent.includes("Verification failed"),
          180000,
        );
        const phases = new Set();
        const monitor = new MutationObserver(() => {
          const state = row()
            ?.querySelector("[role=status]")
            ?.textContent.trim()
            .split(" ")[0];
          if (state) phases.add(state);
        });
        monitor.observe(document.body, {
          childList: true,
          subtree: true,
          characterData: true,
        });
        await click("Retry", () => row());
        await wait(
          "finished",
          () => row()?.textContent.includes("complete"),
          360000,
        );
        monitor.disconnect();
        for (const expected of [
          "verifying",
          "staging",
          "replacing",
          "checking",
        ]) {
          if (!phases.has(expected)) throw Error("missing phase " + expected);
        }
        const bar = row().querySelector("progress");
        if (!bar || bar.value !== bar.max || bar.max <= 2 ** 31)
          throw Error("incomplete progress");
      }
    } else if (phase === "inspect") {
      await click("Score");
      await click("Verify");
      await wait(
        "inventory",
        () => document.body.textContent.includes("Verified all managed files."),
        120000,
      );
      await wait("ready", () => button("Play"));
    } else throw Error("unknown phase");
    document.title = "MGTEST PASS " + phase;
  } catch (e) {
    document.title = "MGTEST FAIL " + phase + " " + e.message;
  }
});

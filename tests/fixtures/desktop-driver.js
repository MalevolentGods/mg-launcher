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
  const searchFor = (query) => {
    const search = document.querySelector("input[type=search]");
    Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value",
    ).set.call(search, query);
    search.dispatchEvent(new Event("input", { bubbles: true }));
    return search;
  };
  const row = (name = "Score") =>
    document.querySelector('.downloads section[aria-label="' + name + '"]');
  const install = async () => {
    await click("Install");
    await click("Confirm install");
    await wait("active", () => document.querySelector(".downloads progress"));
  };
  try {
    if (["fill", "upgrade", "index", "populated"].includes(phase)) {
      if (phase !== "populated")
        await wait("verified", () => button("Catalog verified"));
      await click("Library");
      const product = (id) => () =>
        document.querySelector('[data-product="fixture-' + id + '"]');
      if (phase === "fill") {
        for (const [id, action] of [
          ["score", "Play"],
          ["utility", "Launch"],
          ["gain", "Manage"],
        ]) {
          if (id === "gain") {
            await click("Choose parts", product(id));
            await click("Install");
          } else await click("Install", product(id));
          await click("Confirm install");
          await wait("installed " + id, () => button(action));
          if (id === "gain") await click("Library");
        }
      } else if (phase === "upgrade") {
        await click("Update all");
        await click("Confirm updates");
        await wait("three updated", () =>
          document.querySelector(".batch[data-outcome=success]"),
        );
        product("score")().querySelector("button").click();
        await click("Pin current version");
        await wait("pin", () => button("Unpin"));
      } else {
        await wait(
          "populated actions",
          () =>
            document.querySelectorAll(".row[data-product]").length === 100 &&
            product("score")()?.textContent.includes("Pinned · 2.0.0") &&
            button("Play", product("score")()) &&
            button("Launch", product("utility")()) &&
            button("Manage", product("gain")()),
        );
        if (phase === "populated") document.title = "MGTEST READY populated";
        // These state assertions are outside the timed interval.
        for (const id of ["score", "utility", "gain"]) {
          product(id)().querySelector("button").click();
          await wait("backup " + id, () =>
            document.body.textContent.includes("Local backup · 1.0.0"),
          );
          await click("Back");
          await wait("library", product(id));
        }
        await click("Downloads");
        await wait(
          "six completed operations",
          () =>
            document.querySelectorAll(".history [data-phase=complete]")
              .length === 6,
        );
        await new Promise((resolve) => setTimeout(resolve, 750));
      }
      document.title = "MGTEST PASS " + phase;
      return;
    }
    if (phase === "seed" || phase === "warm") {
      if (phase === "seed")
        await wait("seed", () => button("Catalog verified"));
      await wait(
        "100 cards",
        () => document.querySelectorAll("button.tile").length === 99,
      );
      if (phase === "seed") {
        await click("Library");
        const rows = () => document.querySelectorAll(".row[data-product]");
        await wait("full library", () => rows().length === 100);
        searchFor("profile-99");
        await wait(
          "last product",
          () =>
            rows().length === 1 &&
            rows()[0].querySelector("strong")?.textContent === "profile-99",
        );
        await click("Discover");
      }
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
      // Prevent the workstation pointer and transitions from affecting a
      // scripted capture. Keep the dialog focus checks and outlines intact.
      const sheet = new CSSStyleSheet();
      sheet.replaceSync(
        "* { pointer-events: none !important; transition: none !important; animation: none !important; }",
      );
      document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
      const shot = async (name) => {
        // WKWebView varies :focus-visible with the last input device. Take
        // neutral page shots after checking focus and restore it afterwards.
        const prior =
          location.protocol === "tauri:" &&
          !document.querySelector("dialog[open]") &&
          document.activeElement instanceof HTMLButtonElement
            ? document.activeElement
            : null;
        prior?.blur();
        await document.fonts.ready;
        await new Promise((resolve) => setTimeout(resolve, 300));
        if (document.querySelectorAll('nav [aria-current="page"]').length !== 1)
          throw Error(name + " missing current page");
        if (name === "components" || name === "install") {
          const presets = [...document.querySelectorAll(".parts label")]
            .find((label) => label.textContent.trim() === "Factory presets")
            ?.querySelector('input[type="checkbox"]');
          if (!presets?.checked || presets.disabled)
            throw Error(name + " missing selected optional Factory presets");
        }
        const ids = [...document.querySelectorAll("[id]")].map((el) => el.id);
        if (new Set(ids).size !== ids.length)
          throw Error(name + " duplicate id");
        for (const el of document.querySelectorAll(
          "button, input, select, progress, dialog[open]",
        )) {
          const labelled = el.getAttribute("aria-labelledby");
          const named = labelled
            ? document.getElementById(labelled)?.textContent?.trim()
            : el.getAttribute("aria-label")?.trim() ||
              (el.matches("button") && el.textContent.trim()) ||
              [...(el.labels ?? [])].some((label) => label.textContent.trim());
          if (!named) throw Error(name + " unnamed " + el.tagName);
        }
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
        if (prior?.isConnected) prior.focus({ preventScroll: true });
        await new Promise((resolve) => setTimeout(resolve, 350));
      };
      await shot("discover");
      await click("Library");
      await shot("library");
      const search = searchFor("No match");
      await wait("empty search", () => button("Clear filters"));
      await shot("empty");
      await click("Clear filters");
      await wait("search focus", () => document.activeElement === search);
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
      await click("Back");
      await wait(
        "tile focus",
        () =>
          document.activeElement?.querySelector("strong")?.textContent ===
            "Gain" && document.activeElement.matches("button.tile"),
      );
      await click("Settings");
      scrollTo(0, 0);
      await click("Open folder");
      await shot("settings");
      if (document.querySelector("[role=alert]"))
        throw Error("Default folder lookup failed");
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
        () =>
          row()?.querySelector("progress")?.value === 256 * 1024 &&
          row().textContent.includes("64 KiB/s"),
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
      const folder = await wait("open folder", () =>
        button("Open folder", document.querySelector(".settings details")),
      );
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
      await wait("verified batch", () =>
        document.querySelector(".batch[data-outcome=success]"),
      );
      await shot("updated");
      await click("Catalog verified");
      await wait("version three", () =>
        product("score")().textContent.includes("3.0.0"),
      );
      await click("Update all");
      await click("Confirm updates");
      const result = await wait("partial update", () =>
        document.querySelector(".batch[data-outcome=attention]"),
      );
      if (
        !result.textContent.includes("2 of 3 updates verified. Check Utility")
      )
        throw Error(result.textContent);
      await shot("partial");
      await click("Review downloads");
      await click("Retry", () => row("Utility"));
      await wait(
        "utility retry",
        () => row("Utility")?.dataset.phase === "complete",
      );
      await click("Library");
      await wait("Utility verified", () =>
        product("utility")().textContent.includes("Installed · 3.0.0"),
      );
      product("score")().querySelector("button").click();
      await click("Pin current version");
      (await wait("pin", () => button("Unpin"))).scrollIntoView({
        block: "center",
      });
      await shot("pinned");
      await click("Unpin");
      await wait("unpinned", () => button("Pin current version"));
      const previewShot = async (label, tag, action) => {
        await click(label);
        await wait("confirmation", () => button("Confirm " + action));
        await shot(tag);
        await click("Cancel");
      };
      await previewShot("Restore local backup · 2.0.0", "rollback", "restore");
      await previewShot("Uninstall", "uninstall", "uninstall");
      await click("Verify");
      // The health snapshot can enable Repair one render before Verify
      // supplies the missing-file message. Wait for both before scrolling.
      const repair = await wait(
        "damaged inventory",
        () =>
          document
            .querySelector('[aria-label="Verification result"]')
            ?.textContent.includes("Missing · ") && button("Repair"),
      );
      repair.focus({ preventScroll: true });
      await document.fonts.ready;
      await wait("repair at bottom", () => {
        const height = document.documentElement.scrollHeight;
        scrollTo(0, height);
        return (
          Math.abs(scrollY + innerHeight - height) <= 1 &&
          repair.getBoundingClientRect().bottom <= innerHeight + 1
        );
      });
      await shot("damaged");
      await click("Repair");
      await wait("repair preview", () => button("Confirm repair"));
      await shot("repair");
      await click("Confirm repair");
      await wait(
        "repair complete",
        () => button("Play") && button("Verify") && !button("Repair"),
      );
      await click("Verify");
      await wait("inventory restored", () =>
        document.body.textContent.includes("Verified all managed files."),
      );
      const verified = document.querySelector(
        '[aria-label="Verification result"]',
      );
      verified.scrollIntoView({ block: "center" });
      await wait(
        "visible repair result",
        () => verified.getBoundingClientRect().bottom <= innerHeight + 1,
      );
      await shot("repaired");
      // Exercise actual contrast rules in the isolated WebView without
      // changing OS accessibility settings or the baseline captures.
      // Drop the capture overrides first so they cannot mask broken motion rules.
      document.adoptedStyleSheets = document.adoptedStyleSheets.filter(
        (style) => style !== sheet,
      );
      const media = [...document.styleSheets]
        .flatMap((s) => [...s.cssRules])
        .filter((r) => r instanceof CSSMediaRule);
      const applyPreference = (condition) => {
        const rules = media
          .filter((r) =>
            r.conditionText.replaceAll(" ", "").includes(condition),
          )
          .flatMap((r) => [...r.cssRules].map((rule) => rule.cssText));
        if (!rules.length) throw Error("Missing " + condition);
        const preference = new CSSStyleSheet();
        preference.replaceSync(rules.join("\n"));
        document.adoptedStyleSheets = [
          ...document.adoptedStyleSheets,
          preference,
        ];
      };
      applyPreference("prefers-reduced-motion:reduce");
      applyPreference("forced-colors:active");
      const uninstall = button("Uninstall");
      uninstall.focus();
      await click("Uninstall");
      const modal = await wait("accessible preview", () =>
        document.querySelector("dialog[open]"),
      );
      const cancel = button("Cancel", modal);
      if (
        getComputedStyle(modal).animationName !== "none" ||
        getComputedStyle(cancel).transitionDuration !== "0s"
      )
        throw Error(
          "Reduced motion left dialog animation or transition active",
        );
      if (
        document.activeElement !== cancel ||
        getComputedStyle(cancel).outlineWidth !== "3px" ||
        !document
          .getElementById(modal.getAttribute("aria-labelledby"))
          ?.textContent.includes("Score")
      )
        throw Error("Contrast focus or name missing");
      const sizes = [...modal.querySelectorAll("h2,p,dt,dd,button")].map(
        (el) => [el, parseFloat(getComputedStyle(el).fontSize)],
      );
      for (const [el, px] of sizes) el.style.fontSize = px * 1.25 + "px";
      await new Promise((resolve) => setTimeout(resolve, 250));
      if (
        modal.scrollWidth > modal.clientWidth + 1 ||
        sizes.some(
          ([el, px]) =>
            parseFloat(getComputedStyle(el).fontSize) < px * 1.24 ||
            el.scrollWidth > el.clientWidth + 1,
        )
      )
        throw Error("Scaled preview clipped");
      await click("Cancel");
      await wait("modal closed", () => !document.querySelector("dialog[open]"));
      if (document.activeElement !== uninstall)
        throw Error("Uninstall did not regain focus");
      await click("Downloads");
      const details = await wait("history", () =>
        document.querySelector(".history"),
      );
      details.open = true;
      if (!details.querySelector('[role="status"][aria-atomic=true]'))
        throw Error("History lacks status semantics");
    } else if (["score", "utility", "recovery"].includes(phase)) {
      if (
        document.querySelector(".profile")?.textContent !==
        "Isolated test profile"
      )
        throw Error("Missing isolation indicator");
      const recovery = phase === "recovery";
      const name = phase === "utility" ? "Utility" : "Score";
      const card = () =>
        document.querySelector(
          '[data-product="fixture-' + name.toLowerCase() + '"]',
        );
      const version = (n) =>
        wait("installed " + n, () =>
          card()?.textContent.includes("Installed · " + n + ".0.0"),
        );
      const recover = async (message) => {
        await click("Downloads");
        const failed = () =>
          document.querySelector(
            '.downloads section[aria-label="Score"][data-phase="failed"]',
          );
        await wait(message, () => failed()?.textContent.includes(message));
        if (message === "Verification failed") {
          await click("Library");
          await wait(
            "version one retained",
            () =>
              card()?.textContent.includes("1.0.0 → 2.0.0") &&
              button("Play", card()),
          );
          await click("Downloads");
        }
        await click("Retry", failed);
        await click("Library");
      };
      await click("Library");
      await click("Install", card);
      await click("Confirm install");
      if (recovery) await recover("Transfer interrupted");
      await version(1);
      if (!recovery) await click(name === "Score" ? "Play" : "Launch", card);
      document.title = "MGTEST READY installed";
      await click("Update", card);
      await click("Confirm update");
      if (recovery) await recover("Verification failed");
      await version(2);
      card().querySelector("[data-details]").click();
      if (recovery) {
        await click("Restore local backup · 1.0.0");
        await click("Confirm restore");
        await wait(
          "pinned rollback",
          () =>
            button("Unpin") &&
            document
              .querySelector(".product-nav")
              ?.textContent.includes("Installed · 1.0.0"),
        );
      } else {
        await click("Uninstall");
        await click("Confirm uninstall");
        await wait("removed", () => button("Install") && !button("Uninstall"));
      }
    } else if (phase === "walk") {
      await wait("verified", () => button("Catalog verified"));
      if (
        document.querySelector(".profile")?.textContent !==
        "Isolated test profile"
      )
        throw Error("Missing isolation indicator");
      const gain = () =>
        document.querySelector('[data-product="fixture-gain"]');
      const pending = () =>
        document.querySelector(
          '.downloads section[aria-label="Gain"][data-phase="waiting"]',
        );
      {
        (
          await wait("Gain", () =>
            [...document.querySelectorAll("button.tile")].find(
              (b) => b.querySelector("strong")?.textContent === "Gain",
            ),
          )
        ).click();
        await wait("Gain parts", () => document.querySelector(".parts"));
        await click("Install");
        const dialog = await wait("confirmation", () =>
          document.querySelector("dialog[open]"),
        );
        const parts = dialog.querySelector("dd").textContent.split(", ").sort();
        if (
          parts.join(",") !== "Factory presets,VST3" ||
          !dialog.textContent.includes("No administrator access") ||
          document.activeElement !== button("Cancel", dialog)
        )
          throw Error("Unexpected confirmation " + parts);
        await click("Confirm install");
        await wait("Gain installed", () => button("Manage"));
        await wait("version one", () =>
          document.body.textContent.includes("Installed · 1.0.0"),
        );
        if (button("Update")) throw Error("Premature update");
        document.title = "MGTEST READY installed";
        await click("Update");
        await click("Confirm update");
        await click("Downloads");
        await wait(
          "host delay",
          () =>
            pending()?.textContent.includes(
              "A simulated music app is using Gain. The update can’t start until that app closes.",
            ) &&
            pending().textContent.includes("then choose Retry") &&
            !pending().querySelector("progress") &&
            button("Retry", pending()),
        );
        document.title = "MGTEST READY waiting";
        await wait("host release", () =>
          pending()?.textContent.includes(
            "The music app has closed. Choose Retry to update Gain.",
          ),
        );
        await click("Retry", pending);
        await wait("completed update", () =>
          [
            ...document.querySelectorAll(
              '.history section[aria-label="Gain"][data-phase="complete"]',
            ),
          ].some((r) => r.textContent.includes("update")),
        );
        await click("Library");
        await wait(
          "version two",
          () =>
            gain()?.textContent.includes("Installed · 2.0.0") &&
            button("Manage", gain()),
        );
      }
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
    } else if (["drop", "outage", "throttle"].includes(phase)) {
      await wait("verified", () => button("Catalog verified"));
      await click("Downloads");
      await wait("saved download", () => row());
      const attempt = row().querySelector("small").textContent;
      await click(phase === "drop" ? "Resume" : "Retry", () => row());
      const message = {
        drop: "Transfer interrupted. Choose Retry",
        outage: "service is offline",
        throttle: "Retry after",
      }[phase];
      await wait(
        message,
        () =>
          row()?.dataset.phase === "failed" &&
          row().querySelector("small").textContent !== attempt &&
          row().textContent.includes(message) &&
          button("Retry", row()),
      );
      if (phase === "throttle") {
        await click("Retry", () => row());
        await new Promise((resolve) => setTimeout(resolve, 500));
        if (!row()?.textContent.includes("Retry after"))
          throw Error("early retry bypassed delay");
      }
    } else if (["interrupt", "retry", "recover"].includes(phase)) {
      await click("Downloads");
      await click(phase === "recover" ? "Retry" : "Resume", () => row());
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

# Gain smoke test

Double-click **Start Usability.command** on Mac or **Start Usability.cmd**
on Windows in the prepared checkout. Keep the terminal and browser on
the facilitator's screen. Click **Start launcher**. Only show the launcher
to the participant. Stop if the “Isolated test profile” indicator is missing.

## Run the four checks

| Step | Ask the participant | What to look for |
| --- | --- | --- |
| Install | “Can you install Gain?” | The app shows Gain 1.0.0 installed. |
| Find the update | “Can you find an update for Gain?” | First click **Offer update + simulate busy host** in the panel. Update should appear on the open Gain page within a few seconds. |
| Understand the delay | “Try the update. What happened?” | After confirmation, Downloads explains that a simulated music app is using Gain. The download has not started. Can they explain the delay? |
| Retry | “Can you finish the update now?” | Click **Release host**. Downloads confirms the music app has closed. They choose Retry. Library shows Gain 2.0.0 installed. |

No real host or plugin location is involved. The panel offers version 2
and simulates the delay. The participant starts the update. If the offer
doesn't appear, mark the second check **No** before trying a manual
catalog refresh from Library. You can stop and save at any step.

## Record results

- **Did it work?** Choose Yes if the app behaved as expected, No if it failed.
- **Did they understand?** Choose Yes if they understood without help,
  No if they were confused or needed a hint.
- Leave either answer **Skipped** if you couldn't judge it. For example,
  if the Update button never appeared, the app failed the check and you
  can skip judging the participant's understanding.

Click **Save smoke test** once before quitting. Keep the panel open until
it confirms the save. Start a fresh session for each person. No free text
or technical details are required. The platform and OS are recorded locally.

## Local reports and rehearsal

Each machine writes results under `artifacts/story/smoke-tests/` and
generates `artifacts/story/smoke-tests.md`. To combine results, copy the
Windows JSON files into the Mac smoke-tests folder without renaming them
and run `npm run usability:report` with the pinned tools. The smoke checks
are separate from the detailed first-use evidence for T128. Existing
`observations/` files and `usability.md` are left alone.

The launchers use cached dependencies offline. Leave port 1432 free for
live sessions. If the panel doesn't open, use the private address printed
in the terminal. For automated rehearsal, free port 1433 and run
`./"Start Usability.command" --rehearse` on Mac or
`call "Start Usability.cmd" --rehearse` in Command Prompt on Windows.
The rehearsal drives the facilitator panel in jsdom and the launcher
in one desktop WebView session. Its synthetic report is temporary.

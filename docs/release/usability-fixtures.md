# First-use fixture walkthrough

Run separately with a first-time participant on Apple Silicon and on
Windows x64. Use an ordinary signed-in session and a fresh run per person.
Keep the terminal and scoring notes out of sight. Use no real files, plugin
locations, host applications or administrator prompts. Stop if the isolated
test profile indicator is missing. Use the pinned development tools with
port 1432 free and run `npm run test:usability` from the repository root.

## Participant tasks

Read one prompt at a time. Allow the participant to work unassisted. Record
their first answer before asking the next question. Avoid explaining the UI.

1. “Find Gain and prepare to install it. Stop at the confirmation screen.
   What will be installed if you continue?”
2. “Complete the installation.” Wait for the facilitator setup below.
   “Check the catalog for changes and try to update Gain. What happened
   and why?”
3. “Where would you go and what would you do to continue?”

## Facilitator notes

Record the visible component list on confirmation, including any optional
changes. After installation completes, enter `hold` in the terminal. Wait
for `held` before the second part of prompt 2. This creates a simulated host
marker and offers version 2. The participant must initiate the update.
Keep the marker until the first answers are recorded. If the participant
gets stuck, record where and count the answer as unassisted only if no
hint was given. Enter `clear` and wait for `released`. Ask the participant to
continue. Check that the installed version becomes 2.0.0. Quit the app
normally to clean up the temporary session. Start a new run to repeat.

Score one point for each exact match in meaning with the displayed state.
The first answer should cover all selected components and exclude unselected
ones. The second should identify a busy test host. The third should locate
the delayed Gain item in Downloads and identify Retry after the host closes.
Record failures even if later attempts succeed. Require 3/3 on each platform.
Do not count a facilitator rehearsal as participant evidence.

## Separate accessibility pass

After the uncoached questions, repeat in a fresh session. Use the keyboard
to reach Gain, inspect the preview, cancel and reopen it, then finish the
install. Check Tab and Shift+Tab order, visible focus, Enter and Space,
initial focus on Cancel and return to the trigger. Check that busy, retry
and completion states are understandable without color. Record any clipped
text at 800 × 560 and 1152 × 768. When available, record VoiceOver or
Narrator announcements for the dialog, progress and status. Mark checks
that were skipped as untested.

## Blank observation record

Keep raw notes local. Do not include personal identifiers or file paths.
Use one copy per platform. Only completed observations belong in
`artifacts/story/usability.md` for review against T128.

- Platform, OS, fixture revision and window size
- First use confirmed and no coaching confirmed
- Selected components shown / answer / score
- Delay shown / answer / score
- Continuation shown / answer / score
- First obstacle, hints given, outcome after release and final version
- Keyboard, assistive technology and scaling observations
- Total out of three and follow-up issues

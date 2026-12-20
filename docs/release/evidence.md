# Local validation evidence

Keep local results in `artifacts/qualification/<revision>/<platform>/`. Use
`artifacts/story/` for development runs. Keep downloaded assets, test databases,
personal files, private profiles, signing material and raw output outside reports.

Record the scenario ID, revision, build version and SHA-256, OS, processor,
tool and host versions, test profile, product IDs and versions, signer roles and
public key IDs, retention, preconditions, expected and observed behavior, status,
relative evidence paths and open failures. Use operation UUID, stage, duration,
safe outcome and retry code to link local diagnostics. Replace absolute roots with
scope labels. Omit usernames, credentials, query strings, command arguments, DAW
projects, personal paths and host output. Review screenshots before retaining them.

Mark unrun checks missing. A failure or missing required result blocks release.
Fixture evidence applies only to the isolated profile.

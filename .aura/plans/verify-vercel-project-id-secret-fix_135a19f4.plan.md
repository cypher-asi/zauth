---
name: Verify VERCEL_PROJECT_ID secret fix
overview: Get a production deploy to run after the secret change, confirm from its log that there is no VERCEL_PROJECT_ID warning, and check that zauth.zero.tech serves main's head while zpay.zero.tech stays the same.
created_at: 2026-12-09T07:04:35Z
author: e27047ea55e6456e2f4c01e3647d5a00948d5e43f31c8d2cf0e8e9bc49b52406
model: claude/claude-opus-5-5
machine: aura-eng165-e270
todos:
- id: log-line
  content: Add a 'secret matches' log line to vercel-project-id.sh
  status: pending
- id: ship
  content: Ship through the merge queue to trigger a production deploy
  status: pending
- id: verify
  content: Check the deploy log, the live bundle SHA, /health, /ready and zpay
  status: pending
---

# Verify VERCEL_PROJECT_ID secret fix

Get a production deploy to run after the secret change, confirm from its log that there is no VERCEL_PROJECT_ID warning, and check that zauth.zero.tech serves main's head while zpay.zero.tech stays the same.

## Todos

- [ ] Add a 'secret matches' log line to vercel-project-id.sh
- [ ] Ship through the merge queue to trigger a production deploy
- [ ] Check the deploy log, the live bundle SHA, /health, /ready and zpay

<!-- end of generated header: edit below -->

## Findings so far
- The deploy for main commit ad17d768 (run 48245154368) finished successfully at 06:50. It still printed the old warning because it ran before the secret was changed. The live bundle `index-DADzrAjD.js` contains ad17d768, `/health` returns 200 and `/ready` returns ready.
- The bot token can't rerun jobs: `gh run rerun` and the REST rerun endpoint both return 403 "Resource not accessible by integration". The workflow also has no `workflow_dispatch` trigger. That leaves one way to start a new production deploy: land a commit on main through the merge queue.

## Change
- In `.github/scripts/vercel-project-id.sh`, when the secret matches the project found by domain, print a line that says so (`VERCEL_PROJECT_ID matches the project of zauth.zero.tech: <id>`). This makes the check readable straight from the log. When they differ, it still warns as before. Nothing changes about which project the deploy goes to.
- Ship it. The merge creates a new main head, and CI deploys that head to production.

## Verification
- Read the deploy job log of the new main run: no `VERCEL_PROJECT_ID is not the ... project` warning, and the new "matches" line is present.
- Fetch the live bundle and look for the new head SHA. Check `/health` and `/ready`.
- Compare zpay.zero.tech's asset paths with the baseline taken before the deploy.

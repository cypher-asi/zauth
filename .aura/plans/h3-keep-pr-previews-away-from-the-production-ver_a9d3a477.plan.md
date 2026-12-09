---
name: 'H3: keep PR previews away from the production Vercel token'
overview: Move the PR preview job off the production GitHub environment onto a separate, opt-in preview environment with its own secret names, keep the main-only production deploy unchanged, and report the GitHub/Vercel settings only the user can change.
created_at: 2026-12-09T16:44:30Z
author: 56295c7ad236369ab4334a54100ec064502ac03149ae3111798fe525cdb6c1c4
model: claude/claude-opus-5-5
machine: aura-eng168-5629
todos:
- id: wf
  content: Rewrite deploy-preview onto zauth-vercel-preview-env with opt-in gate and production-project guard; update header comment
  status: pending
- id: check
  content: Validate the workflow YAML (actionlint or yaml parse) and the guard script logic
  status: pending
- id: ship
  content: Ship through the merge queue and report required user setup
  status: pending
---

# H3: keep PR previews away from the production Vercel token

Move the PR preview job off the production GitHub environment onto a separate, opt-in preview environment with its own secret names, keep the main-only production deploy unchanged, and report the GitHub/Vercel settings only the user can change.

## Todos

- [ ] Rewrite deploy-preview onto zauth-vercel-preview-env with opt-in gate and production-project guard; update header comment
- [ ] Validate the workflow YAML (actionlint or yaml parse) and the guard script logic
- [ ] Ship through the merge queue and report required user setup

<!-- end of generated header: edit below -->

## Finding

`deploy-preview` in `.github/workflows/ci.yml` runs on `pull_request` with `environment: zauth-vercel-production-env`, runs the PR's `.github/scripts/vercel-project-id.sh` with the production `VERCEL_TOKEN`, and uploads the PR source. The GitHub API shows that environment has no protection rules and no deployment branch policy, so any branch's workflow (a PR can edit `ci.yml` itself) can read those secrets. The workflow edit removes the reference from main; only an environment branch policy (user action) stops a PR that adds it back.

## Change

- `deploy-preview` uses a new environment `zauth-vercel-preview-env` and secrets with their own names (`VERCEL_PREVIEW_TOKEN`, `VERCEL_PREVIEW_ORG_ID`, `VERCEL_PREVIEW_PROJECT_ID`), so a repo-level `VERCEL_TOKEN` can never fall through into a PR job.
- The job only runs when the repo variable `VERCEL_PREVIEWS_ENABLED` is `true` and the PR comes from this repo; until then previews are off and CI is unaffected.
- No production-domain lookup in the preview job. Before deploying it refuses a preview project that serves `zauth.zero.tech` (catches the production project being configured as the preview one).
- `deploy-production` stays as it is (push to main only, needs all checks).
- Header comment rewritten to state the trust model.

## Other workflows

`ci.yml` is the only workflow; no `pull_request_target`, `workflow_run`, or other secret use in PR jobs.

## Decisions

- Previews default to off rather than gated on reviewer approval, since a same-team Vercel token reaches every project in its team.
- The preview token must be scoped to a separate Vercel team holding only the preview project.

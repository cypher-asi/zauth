---
name: Auth UI in machina-2's visual language
overview: Restyle zauth's web sign-in, sign-up, email verification, password reset, recovery and join screens into machina-2's split-card login look, and bring the shared pieces (type scale, buttons, links, alerts, tabs, top bar) in line so the signed-in pages sit comfortably next to them. Behavior, routes, API calls and test selectors stay as they are.
created_at: 2026-12-09T05:46:52Z
author: ba4f087aa1516b6ba7d34dda4de521ad0f91d9d42a1cd420436ebaf751fd1bb6
machine: local
todos:
- id: branch
  content: Start task branch with git_start_task and install web deps (npm ci, npm run wasm)
  status: completed
- id: tokens
  content: Override type tokens, focus, links, headings, fields, alerts and buttons in web/src/styles.css
  status: in_progress
- id: button
  content: Map primary to ZUI primary and add btn classes in Button.tsx and ButtonLink.tsx
  status: pending
- id: wordmark
  content: Add Wordmark component and restyle Layout top bar and nav links
  status: pending
- id: tabs
  content: Rewrite Tabs.tsx as machina-style underlined tab bar keeping roles, ids and keys
  status: pending
- id: authlayout
  content: Add AuthLayout, AuthArt and web/src/auth.css; import it in main.tsx
  status: pending
- id: pages
  content: Switch Welcome, SignIn, SignUp (+subflows), Recover, Join, VerifyEmail, ForgotPassword, ResetPassword, OAuthCallback to AuthLayout and secondary subtitles
  status: pending
- id: choices
  content: Restyle SignUp choices, recovery phrases, token box and fingerprint for the narrow pane
  status: pending
- id: head
  content: Update index.html theme-color/color-scheme and redraw favicon.svg in palette
  status: pending
- id: checks
  content: Run lint, typecheck, unit tests, build and e2e against a zid-server build
  status: pending
- id: visual
  content: Screenshot auth screens at desktop and mobile, compare to machina-2, fix gaps, publish preview port
  status: pending
- id: ship
  content: Ship with git_ship and report adopted and omitted machina-2 elements
  status: pending
---

# Auth UI in machina-2's visual language

Restyle zauth's web sign-in, sign-up, email verification, password reset, recovery and join screens into machina-2's split-card login look, and bring the shared pieces (type scale, buttons, links, alerts, tabs, top bar) in line so the signed-in pages sit comfortably next to them. Behavior, routes, API calls and test selectors stay as they are.

## Todos

- [x] Start task branch with git_start_task and install web deps (npm ci, npm run wasm)
- [~] Override type tokens, focus, links, headings, fields, alerts and buttons in web/src/styles.css
- [ ] Map primary to ZUI primary and add btn classes in Button.tsx and ButtonLink.tsx
- [ ] Add Wordmark component and restyle Layout top bar and nav links
- [ ] Rewrite Tabs.tsx as machina-style underlined tab bar keeping roles, ids and keys
- [ ] Add AuthLayout, AuthArt and web/src/auth.css; import it in main.tsx
- [ ] Switch Welcome, SignIn, SignUp (+subflows), Recover, Join, VerifyEmail, ForgotPassword, ResetPassword, OAuthCallback to AuthLayout and secondary subtitles
- [ ] Restyle SignUp choices, recovery phrases, token box and fingerprint for the narrow pane
- [ ] Update index.html theme-color/color-scheme and redraw favicon.svg in palette
- [ ] Run lint, typecheck, unit tests, build and e2e against a zid-server build
- [ ] Screenshot auth screens at desktop and mobile, compare to machina-2, fix gaps, publish preview port
- [ ] Ship with git_ship and report adopted and omitted machina-2 elements

<!-- end of generated header: edit below -->

## What the two apps look like today

Both apps already share one palette: machina-2's `frontend/src/index.css` defines its Tailwind tokens as "the ZUI palette", and zauth's web app (`web/`) renders with `@cypher-asi/zui`, whose dark theme has the same values (`#09090b` background, `#0e0e10` panel, `#17171a`/`#1f1f23` lines, `#e6e8eb` text, `#969696` muted, `#6b7280` faint, `#01f4cb` accent, square corners, Inter and JetBrains Mono). So this is not a colour migration. What differs is how the pieces are used:

- **Login layout.** machina-2's `auth/Login.tsx` centers one bordered panel (`bg-panel`, `border-line`, `shadow-2xl`, 120ms fade-in) on the page background: 384px wide on phones, up to 960px and at least 600px tall on desktop. The left column has the wordmark at the top and the form pushed to the bottom; the right two-thirds is a decorative art panel behind a left border, hidden below 768px. There is no top bar on the login screen. zauth instead puts every auth page in the app shell (ZUI Topbar with nav, a 480px column, a footer).
- **Type scale.** machina-2 uses 14px body, 13px controls and secondary text, 12px labels and 11px footnotes; its login title is 14px medium with a 13px muted subtitle. ZUI sets every `--text-*` token to 12px, while its `Heading` draws h1 at 40px bold, h2 at 24px and h3 at 20px, so zauth's titles shout.
- **Buttons.** machina-2's primary button is neutral (raised panel colour, `#1f1f23` border, lighter on hover), 32px tall, with no minimum width and a spinner while loading. zauth maps its primary button to ZUI's `filled` variant (solid cyan), 36px tall with a 200px minimum width.
- **Links, errors, tabs.** machina-2 links are medium-weight text-colour with an underline on hover, and footnote links go from muted to white. Errors are short red lines or a tinted Notice box (tone border at 25%, tone fill at 5%, a small status dot). Tabs are 12px medium labels with a 1px accent underline under the selected tab. zauth uses cyan underlined links, alerts with a 2px left border, and ZUI ghost buttons with a cyan glow as tabs.
- **Focus.** machina-2 uses a 1px, 70% white outline offset by 1px; ZUI uses a 2px white ring.

## What I adopt and what I leave out

Adopted: the split login card and its proportions, wordmark on top and form at the bottom, the footnote line under a hairline border, the 13px/12px/11px type scale and the small titles, neutral raised primary buttons at 32px, machina's link, Notice-style alert, underlined-tab and focus treatments, and the fade-in on entry plus a short fade-up when a step changes (both turned off under `prefers-reduced-motion`).

Left out, and why:

- machina-2's art image (`machina-login_icon.png`) and its logo are Machina's brand. zauth gets its own art panel drawn in CSS and inline SVG instead: a faint line grid, a soft accent glow and a large outlined "Z" mark, with a small mono caption.
- machina-2's Tailwind setup and `lucide-react` icons. zauth stays on ZUI plus plain CSS, so no new dependencies; ZUI's `Spinner` already gives the in-button loader.
- machina-2's sidebar app shell. The signed-in pages keep zauth's top navigation; only its styling changes. Rebuilding the shell is a separate, larger job.
- The sliding tab indicator, which needs per-frame layout measurement. A static accent underline gives the same look.

## How the auth shell works

A new `web/src/components/AuthLayout.tsx` replaces `Layout` on the signed-out flows. It renders a centered `main.auth-card` with two parts:

- `.auth-pane`, about 440px wide on desktop (wider than machina's 320px because zauth's device-setup, phrase and join steps are longer): a home link with the new `Wordmark` (`aria-label="zid home"`, as today), then `.auth-body` holding the page's content, pushed to the bottom with `margin-top: auto`, then a footnote row ("zid by zero.tech", "Service status", `CommitLink`) under a hairline border in 11px faint text.
- `AuthArt`, a decorative `aria-hidden` panel, hidden below 768px.

Pages that switch to `AuthLayout`: `Welcome`, `SignIn` (including the re-authentication step of the upgrade), `SignUp` and its three sub-flows, `Recover` (including the new recovery phrases step), `Join` and `JoinWaiting`, `VerifyEmail`, `ForgotPassword`, `ResetPassword` and `OAuthCallback`. `Upgrade`, `NotFound`, `Status` and the account pages stay in `Layout`, because they need the navigation and the sign-out button that the e2e tests click via `getByRole('navigation')`.

On these pages the subtitle under each title moves from ZUI `Text variant="muted"` (`#6b7280`) to `variant="secondary"` (`#969696`), matching machina's subtitle colour. Small footnotes stay muted, matching machina's faint footnotes. On `SignUp`, the three choice cards become stacked rows that fit the narrower column, each with a 13px title, a 12px description and hover lift. The accessible names stay the same, so `getByRole('button', { name: /Email and password/ })` still matches.

The content security policy allows styles only from `'self'`, so everything goes in stylesheets: no inline `style` attributes and no injected `<style>` tags. The SVG mark uses presentation attributes and `currentColor`.

## Shared pieces the rest of the app picks up

- **Tokens** (`web/src/styles.css`, top): override ZUI's type tokens to machina's scale (`--text-2xs` 11px, `--text-xs` 12px, `--text-sm` and `--text-base` 13px, `--text-lg` 14px). Set the machina focus outline, and set links to medium-weight primary text with an underline on hover. Footer and footnote links go from muted to white.
- **Headings**: inside the app (`.app` and `.auth`), h1 becomes 15px semibold, and h2/h3 become 13px medium, like machina's pane headers. These element selectors outrank ZUI's module classes, so `PageTitle` and `Section` need no code change.
- **Buttons** (`web/src/components/Button.tsx`, `ButtonLink.tsx`): `primary` maps to ZUI's `primary` (neutral raised) instead of `filled`. Every button gets stable `btn btn-<variant>` classes, which the stylesheet uses to set 32px height, 12px side padding, 13px text, no minimum width, and machina's `#1f1f23` border on primary and secondary. `busy` keeps the spinner and `aria-busy`.
- **Fields** (`.field`): 32px inputs, 12px medium labels in `#969696`, error text in the error colour. The markup and labels are unchanged.
- **Alerts** (`.alert` in CSS only): a 1px tone border at 25% over a 5% tone fill, 12px/16px padding, 13px text, and an 8px round status dot before the content. Roles (`alert`/`status`) are unchanged.
- **Tabs** (`web/src/components/Tabs.tsx`): plain `button role="tab"` elements styled as machina's underlined bar (12px medium, muted to white, a 1px accent underline on the selected tab, and an inset bottom hairline on the list). The tablist/tab/tabpanel roles, ids, `aria-selected` and the arrow/Home/End keys stay exactly as they are.
- **Top bar** (`web/src/components/Layout.tsx`): the brand becomes the `Wordmark` (outlined Z mark plus "zid" set uppercase, semibold, -0.02em tracking). Nav links become machina-style text links (muted, white on hover, white with a raised background when active). The bar is 40px tall. `Sign out` stays a `Button` inside `nav`.
- **Recovery phrases, token box, fingerprint, choice rows**: retuned to the new scale (mono 13px on the raised panel colour with a hairline border). The class names (`ol.phrases li`, `.badge`, `.token-box`) stay, because the e2e tests use them.
- **Head**: `web/index.html` gets `theme-color #09090b` and `color-scheme: dark`. `web/public/favicon.svg` is redrawn in the new mark's colours, white Z on near-black with square corners, replacing the off-palette blue.

Auth-only CSS goes in a new `web/src/auth.css`, imported in `main.tsx` after `styles.css`, so no stylesheet approaches the 500-line limit.

## Behavior and tests

No route, API call, flow, label, button name, heading level or class used by a test changes, so the e2e specs should pass untouched. I checked the selectors in `web/e2e/*.spec.ts`: tab and button names, `getByLabel` labels, heading names, the `Create an account` link on `/signin` (still unique with no top nav there), `navigation` › `Sign out` (only on `Layout` pages), `ol.phrases li`, `.badge` and `dd code`. `watchConsole` fails a test on console errors, which is another reason to keep every style CSP-safe. If a selector does have to change, the spec changes with it.

## Verification

From `web/`: `npm ci`, `npm run wasm`, `npm run lint`, `npm run typecheck`, `npm test`, `npm run build`, then `npm run e2e` with `ZID_SERVER_BIN` pointing at a `cargo build -p zid-server` from this branch. If that build is too slow, I'll use the existing `/home/n3o/code/zauth/target/debug/zid-server` and say so. For the look, a throwaway Playwright script (not committed) screenshots `/signin` (all three tabs), `/signup` and its email step, `/forgot-password`, `/reset-password`, `/verify-email` with an invalid token, `/recover`, `/join` and `/account` at 1280px and 390px. I compare these against machina-2's login, then serve the built app with zid-server and publish the port for review.

## Decisions

- The art panel is CSS and SVG with zid's own mark, not machina's image. That keeps zauth's brand separate, works under the CSP, and adds no new asset.
- The auth pages have no top bar, like machina. Signed-in visitors on `/signin?reauth` or `/verify-email` get home through the wordmark link and the existing in-page links.
- Primary actions become neutral raised buttons everywhere, not just on the auth pages, so the account pages do not keep a cyan CTA style the auth pages dropped. The accent stays for links on hover, focus, tab underlines and the art glow.
- There is no `changelog.d/` folder in this repo, so no changelog entry.

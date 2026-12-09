---
name: Restyle zauth web app with ZUI
overview: Bring the Cypher ZUI design system (@cypher-asi/zui) into web/ as a pinned git dependency and rebuild the app's look on its components, theme, tokens, type and spacing, without changing any route, flow or API call.
created_at: 2026-12-09T04:13:18Z
author: a0d8a333ae0905ad5b4a0483a1e84e87fd3ba1f5c3c3fbb30d92f58b8f3897f4
machine: local
todos:
- id: start
  content: git_start_task; check whether FEN17's commit-hash footer is on main
  status: completed
- id: before-shots
  content: Build current main and capture before screenshots of every page (throwaway Playwright script, local zid-server)
  status: completed
- id: deps
  content: Add @cypher-asi/zui git dep (9e3d587), @dnd-kit/core, fontsource Inter + JetBrains Mono; add tsconfig.zui.json project reference
  status: completed
- id: docker-ci
  content: Prove npm ci works in node:22-bookworm-slim (no git) on a copy of web/
  status: completed
- id: foundation
  content: main.tsx ThemeProvider + zui styles + fonts; rewrite styles.css on zui tokens only
  status: completed
- id: components
  content: Rebuild Button, Field, TextArea, Alert, Loading, CopyButton, Layout on zui; add ButtonLink, Section, PageTitle, Badge, Tabs, Facts, ItemList, Checkbox
  status: completed
- id: pages-auth
  content: 'Restyle auth pages: welcome, sign-in/up, email, wallet, self-custody, phrases, verify, forgot/reset, oauth callback, recover, join, status, not-found'
  status: completed
  assignee: implement
- id: pages-account
  content: Restyle Account page and pages/account/*
  status: completed
  assignee: implement
- id: pages-devices-ns
  content: Restyle Devices, Namespaces, NamespaceDetail and their subfolders
  status: completed
  assignee: implement
- id: footer
  content: Restyle FEN17's footer (CommitLink) once on main; keep its class styles otherwise
  status: completed
- id: e2e
  content: Update e2e selectors where only markup changed; run e2e if zid-server builds
  status: completed
- id: verify
  content: npm ci, build-wasm, lint, typecheck, test, build all pass; grep styles.css for hex colours
  status: completed
- id: after-shots
  content: Capture after screenshots, publish a preview link
  status: completed
- id: ship
  content: Post decision to channel, git_ship, report to COO11 with pages, dependency method and omissions
  status: in_progress
---

# Restyle zauth web app with ZUI

Bring the Cypher ZUI design system (@cypher-asi/zui) into web/ as a pinned git dependency and rebuild the app's look on its components, theme, tokens, type and spacing, without changing any route, flow or API call.

## Todos

- [x] git_start_task; check whether FEN17's commit-hash footer is on main
- [x] Build current main and capture before screenshots of every page (throwaway Playwright script, local zid-server)
- [x] Add @cypher-asi/zui git dep (9e3d587), @dnd-kit/core, fontsource Inter + JetBrains Mono; add tsconfig.zui.json project reference
- [x] Prove npm ci works in node:22-bookworm-slim (no git) on a copy of web/
- [x] main.tsx ThemeProvider + zui styles + fonts; rewrite styles.css on zui tokens only
- [x] Rebuild Button, Field, TextArea, Alert, Loading, CopyButton, Layout on zui; add ButtonLink, Section, PageTitle, Badge, Tabs, Facts, ItemList, Checkbox
- [x] Restyle auth pages: welcome, sign-in/up, email, wallet, self-custody, phrases, verify, forgot/reset, oauth callback, recover, join, status, not-found (@implement)
- [x] Restyle Account page and pages/account/* (@implement)
- [x] Restyle Devices, Namespaces, NamespaceDetail and their subfolders (@implement)
- [x] Restyle FEN17's footer (CommitLink) once on main; keep its class styles otherwise
- [x] Update e2e selectors where only markup changed; run e2e if zid-server builds
- [x] npm ci, build-wasm, lint, typecheck, test, build all pass; grep styles.css for hex colours
- [x] Capture after screenshots, publish a preview link
- [~] Post decision to channel, git_ship, report to COO11 with pages, dependency method and omissions

<!-- end of generated header: edit below -->

## What "zui" turned out to be

There are two things called zui on this machine. `aura-harness/repos/zui` is a Rust component framework that draws the AURA desktop app on a GPU or in a terminal (tokens in cells, a display list, no DOM). A React app cannot use it. Its web counterpart is **@cypher-asi/zui** ("ZUI, official design system for the Cypher ecosystem"): React components, CSS modules and CSS custom-property tokens, public at `github.com/cypher-asi/zui`. A local copy sits at `/home/n3o/code/zui`, and zero-os/web already uses it. Both share one look: a dark monochrome night palette, square corners (every radius is 0), Inter for UI text and JetBrains Mono for data, a 4px spacing scale and quiet borders. So zauth adopts @cypher-asi/zui, which gives it the look of the aura-harness zui.

## How the design system is brought in

The npm release (0.1.3) cannot be used: it depends on `file:../shared` and its React peer range stops at 18. GitHub `master` (commit `9e3d587cffb5ca61accbd5ee3ad1ae41dfb6c238`, version 0.1.4) fixes both. `web/package.json` gets `"@cypher-asi/zui": "github:cypher-asi/zui#9e3d587cffb5ca61accbd5ee3ad1ae41dfb6c238"`. npm fetches a pinned hosted git dependency as a codeload tarball over HTTPS, so CI and the Vercel image (`node:22-bookworm-slim`, which has no git) do not need git, SSH keys or the aura-harness folder. Nothing is vendored.

The package ships TypeScript source with three gaps that zauth has to cover:

- zui imports `@dnd-kit/core` (Explorer, Item drag) but does not declare it. zauth adds `@dnd-kit/core` as a dependency, or Rollup cannot resolve the barrel.
- Under zauth's stricter compiler flags (`verbatimModuleSyntax`, `noUncheckedIndexedAccess`), zui's source has 24 type errors, and `tsc -b` reports errors in `.ts` files under node_modules. The fix is a new `web/tsconfig.zui.json`. It is a composite project that includes `node_modules/@cypher-asi/zui/src` (test files excluded), uses zui's own strict-but-lighter flags, and emits declarations only, into `node_modules/.tmp/zui-types`. `tsconfig.json` and `tsconfig.app.json` reference it. TypeScript then swaps zui's sources for their `.d.ts` when type-checking the app, so the app keeps every strict flag and zui is still checked under its own flags. I verified this in a scratch project: the build was clean and the app's own errors still surfaced.
- zui names Inter and JetBrains Mono but does not load them. The server's CSP allows only `font-src 'self'`, so the fonts are self-hosted through `@fontsource-variable/inter` and `@fontsource/jetbrains-mono`, which Vite bundles.

The CSP is `style-src 'self'`. Vite extracts all CSS, including zui's CSS modules, into files. React applies zui's `style` props through the CSSOM, which the CSP allows. Do not set `disableTransitionOnChange` on `ThemeProvider`, because it injects a `<style>` tag.

## Theme and app stylesheet

`main.tsx` imports `@cypher-asi/zui/styles` and the fonts, then wraps `App` in zui's `ThemeProvider` with `defaultTheme="dark"`, `defaultAccent="cyan"` and `storageKey="zid-theme"`. `styles.css` is rewritten. The app's own palette (`--bg`, `--accent`, the dark media query and the rest) is deleted, and every remaining rule reads only zui tokens (`--color-*`, `--space-*`, `--text-*`, `--font-*`, `--control-height-*`). What stays is page layout (shell, content width) and a few layout utilities (`.stack`, `.row`, `.spread`, `.choices`). One override is needed: zui's reset sets `#root { height: 100vh }`, which must become a min-height. A grep for hex colours in `styles.css` should come back empty.

## The component layer later work follows

The rule: pages take plain typography and display pieces straight from `@cypher-asi/zui` (`Heading`, `Text`, `Code`, `Label`, `Select`, `Spinner`). zauth's own components in `web/src/components/` add behaviour on top of zui pieces and keep their current props wherever possible, so call sites barely change:

- `Button` wraps zui `Button` and keeps `variant` (primary goes to zui `filled`, secondary to `secondary`, danger to `danger`, link to a small `ghost`), `block`, `busy` (a zui `Spinner` as its icon, plus `aria-busy`) and the `type="button"` default. zui's button has no default `type`, so this default prevents accidental form submits.
- `ButtonLink` (new) is a router `Link` styled as a zui button. It replaces `className="btn btn-…"` on links in Welcome, NotFound and elsewhere.
- `Field` and `TextArea` keep the label, hint, error and aria wiring and render zui `Input` and `Textarea`. `aria-invalid` gets the zui error colour.
- `Alert` keeps `role="alert"` or `role="status"` and its kinds. It is drawn with zui tokens because zui has no inline alert component.
- `Loading` uses zui `Spinner`, and `CopyButton` sits on the new `Button`.
- `Section` (new) is the account-card pattern: a `<section aria-labelledby>` around a zui `Card`, with a zui `Heading` title, an optional actions slot and a danger tone. It replaces the 17 uses of `.card`/`.card-header`. Future credential actions and the upgrade flow add Sections and actions here.
- `PageTitle` (new, an h1 through zui `Heading`), `Badge` (new, zui `Label` with variants), `Tabs` (new, zui `Button`s carrying `role="tab"`, `aria-selected` and keyboard order, because zui's Tabs has no ARIA), `Facts` (new, a `dl` styled with tokens), `ItemList` (new, rows with actions, used by credential, device and member lists) and `Checkbox` (new, a native checkbox using the accent colour).
- `Layout` uses zui `Topbar` for the header: the brand as its title and the `nav` with NavLinks and Sign out as its actions. The content column keeps its current widths. The footer is restyled with tokens. If FEN17's commit-hash footer (`CommitLink`, `.footer-links`, `.footer-commit`) has landed on main, it gets restyled too. If not, the styles for those class names are kept so it looks right when it lands.

## Pages

Every page moves to these components with no change to text, labels, roles, routes, state or API calls. That covers welcome, sign-in (device, email and wallet tabs), sign-up (choices, email, wallet, self-custody, new phrases), verify-email, forgot and reset password, the OAuth callback, recover, join and join-waiting, status, not-found, account (overview, sign-in methods, password, this device, session, add email, change password and passphrase, link wallet), devices (list, approve, check code, confirm) and namespaces (list, detail, settings, members, add member, create). The pages split into three groups by folder, so they can be done side by side once the shared components exist.

## Checks and evidence

Run `npm ci`, `sh scripts/build-wasm.sh`, then `npm run lint`, `typecheck`, `test` and `build` in `web/`. Also run `npm ci` inside `node:22-bookworm-slim` on a copy of `web/` to prove the git dependency installs without git, as in the Vercel image. Selector-only updates go into the Playwright e2e specs where markup changed, such as `locator('.badge', …)`; no assertion is weakened. If a local zid-server builds, run `npm run e2e` before and after. Capture before and after screenshots of each page with a throwaway Playwright script, not committed: the before set from the current main build, the after set from this branch. Signed-in pages are captured through a local zid-server. Publish a preview link.

## Decisions

- The dependency is @cypher-asi/zui from GitHub, pinned to commit `9e3d587`, not vendored and not the broken npm release. Bumping it means changing the commit.
- The theme is zui's dark theme with its cyan accent. The app used to follow the OS light or dark setting; zui's light theme is one prop away (`defaultTheme="system"`).
- Text uses zui's type scale as is (12px tokens on master). Headings use zui `Heading` sizes.
- zui's `Tabs` and `Toggle` are not used because they lack the tab and checkbox semantics the app and its e2e tests rely on. The app's own accessible versions are drawn with zui `Button` and tokens.

## Left out of zui on purpose

ThemePanel and theme switching, Sidebar, Drawer, Explorer, Navigator, Menu and MenuMega, Modal (`window.confirm` stays, so behaviour is unchanged), Toasts, PanelLogin, PanelWizard and PanelDrill, CodeBlock and prism highlighting, Avatar, the status `Badge` (its variants are VM states), Breadcrumb and the `.border-future` corner borders. None of them has a counterpart in the current app. Unused zui CSS may still reach the bundle, because the package does not declare `sideEffects`.

## What could go wrong

- The codeload fetch fails in the Vercel image. The docker check catches this first; the fallback is to vendor `src/` and say so in the report.
- Vite's dev pre-bundling chokes on CSS modules in a node_modules package. The fix is `optimizeDeps.exclude: ['@cypher-asi/zui']`.
- FEN17's footer lands while this branch is in flight. `git_ship` pulls main, and any conflict in `Layout.tsx` or `styles.css` is resolved on this branch.

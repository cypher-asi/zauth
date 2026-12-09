# Restyle guide: moving a zauth page onto ZUI (throwaway, not committed)

The zauth web app (web/) now takes its look from the ZUI design system
(`@cypher-asi/zui`, React + CSS modules). The shared components in
`web/src/components/` are already done; read them (Section.tsx, Button.tsx,
ButtonLink.tsx, Badge.tsx, Facts.tsx, ItemList.tsx, Checkbox.tsx, Tabs.tsx,
PageTitle.tsx) and `web/src/styles.css` first. Your job is to move page files
onto them. ONLY THE LOOK CHANGES: keep every text string, label, aria
attribute, role, route, handler, state, effect, API call and conditional
exactly as is. Never reword user-visible text (Playwright e2e tests match it).
Do not edit files outside the ones you were given.

## Imports
- ZUI pieces: `import { Code, Heading, Select, Text, Input, Textarea } from '@cypher-asi/zui'`
- App pieces (use the `@/` alias):
  - `@/components/PageTitle` -> `PageTitle` (the page's h1)
  - `@/components/Section` -> `Section` (titled card; props title, level 2|3, actions, tone 'default'|'danger', as 'section'|'form', onSubmit, noValidate)
  - `@/components/ButtonLink` -> `ButtonLink` (router Link drawn as a button; to, variant, size, block)
  - `@/components/Button` -> `Button` (variant 'primary'|'secondary'|'danger'|'link', size 'md'|'sm', block, busy)
  - `@/components/Badge` -> `Badge` (tone 'neutral'|'accent'|'danger'|'success')
  - `@/components/Facts` -> `Facts`, `Fact` (label, children)
  - `@/components/ItemList` -> `ItemList`, `ItemRow` (actions, children)
  - `@/components/Checkbox` -> `Checkbox` ({checked, onChange(checked: boolean), children})
  - `@/components/Tabs` -> `Tabs` ({label, tabs, selected, onSelect, children = the panel})
  - Field, TextArea, Alert, AsyncView, Loading, CopyButton, ActionError, OAuthButtons: unchanged APIs.

## Mapping (old markup -> new)
- `<h1>X</h1>` -> `<PageTitle>X</PageTitle>`
- `<section className="card" aria-labelledby="t"><h2 id="t">Title</h2>...</section>`
  -> `<Section title="Title">...</Section>` (Section makes the id and aria-labelledby itself; drop the manual id unless something else references it).
- With `<div className="card-header"><h2 ...>Title</h2>{button}</div>` -> `<Section title="Title" actions={button}>`; give header buttons `size="sm"`.
- `className="card danger-zone"` -> `<Section tone="danger" ...>`
- `<form className="card" onSubmit={submit} noValidate aria-labelledby="t"><h2 id="t">Title</h2>`
  -> `<Section as="form" title="Title" onSubmit={submit} noValidate>`
- A card whose title is an `<h3>` -> `<Section level={3} ...>`
- Other `<h2>`/`<h3>` -> `<Heading level={2}>` / `<Heading level={3}>` from zui. Keep ids.
- `<h2 className="small muted">` (minor headings in `.divided` blocks) -> `<Text as="h2" variant="muted" size="sm" weight="medium" id=...>`
- `<p className="muted">` -> `<Text variant="muted">`; `muted small` or `small muted` -> `<Text variant="muted" size="sm">`; extra classes such as `spaced-top` -> `className="spaced-top"`.
- `<span className="muted small">` -> `<Text as="span" variant="muted" size="sm">`; any other element with `muted`/`small` -> `Text` with a matching `as`.
- `<span className="small">` -> `<Text as="span" size="sm">`.
- Plain `<p>` stays `<p>`. `<strong>`, `<em>` stay.
- `<code>` -> `<Code>`.
- `<Link to=... className="btn btn-primary btn-block">` -> `<ButtonLink to=... block>`;
  `btn btn-secondary` -> `variant="secondary"`; `btn-block` -> `block`. Plain text links (`<Link>`/`<a>` without btn classes) stay as they are.
- `<button className="btn btn-link" ...>` -> `<Button variant="link" ...>`
- Buttons inside list rows, section headers or inline next to text -> add `size="sm"`. Form submit buttons stay `md`.
- `<ul className="list">` -> `<ItemList>`; each `<li key=...>` -> `<ItemRow key=... actions={<>buttons/links/selects</>}>main content</ItemRow>`. The main content is what was in the li's left `<div>`; the actions are the trailing controls. Keep keys. Row links such as "Open" become `<ButtonLink to=... variant="secondary" size="sm">Open</ButtonLink>` only if they were btn-styled; plain links stay plain.
- `<span className="badge badge-accent">` -> `<Badge tone="accent">`; `badge-danger` -> `tone="danger"`; plain `badge` -> `<Badge>`.
- `<dl className="facts"><dt>A</dt><dd>B</dd>...</dl>` -> `<Facts><Fact label="A">B</Fact>...</Facts>`. Keep `<Code>` inside values (the e2e selects `dd code`).
- `<label className="check"><input type="checkbox" checked={x} onChange={(e) => setX(e.target.checked)} /><span>Text</span></label>` -> `<Checkbox checked={x} onChange={setX}>Text</Checkbox>`.
- `<select className="inline-select" ...>` -> zui `<Select size="sm" ...>` (keep aria-label, value, onChange, disabled, options).
- A `<select>` inside `<div className="field"><label>` -> keep the div and label, swap `<select>` for zui `<Select>`.
- Raw `<input>`/`<textarea>` outside Field/TextArea -> zui `Input`/`Textarea` (keep all attributes).
- Tab markup (`div.tabs role=tablist` + buttons + `div role=tabpanel`) -> `<Tabs label="..." tabs={TABS} selected={tab} onSelect={setTab}>panel content</Tabs>`.
- Keep these class names (styled in styles.css): `row`, `stack`, `spread`, `divided`, `spaced-top`, `choices`, `choice`, `phrases`, `fingerprint`, `token-box`, `json`, `oauth-buttons`, `visually-hidden`, `field`, `hint`, `field-error`.
- Classes that no longer exist: `card`, `card-header`, `muted`, `small`, `btn*`, `list`, `badge*`, `facts`, `tab*`, `check`, `inline-select`, `danger-zone`. None may remain in your files.

## Check
`cd web && npx tsc -p tsconfig.app.json && npx eslint <your files>` must be clean.
`grep -nE 'className="[^"]*\b(card|card-header|muted|small|btn|btn-[a-z]+|list|badge|badge-[a-z]+|facts|tabs?|check|inline-select|danger-zone)\b' <your files>` must print nothing.
Run `npx prettier`? No: the repo has no prettier; keep the existing formatting style (2 spaces, no semicolons, single quotes, ~120 columns).

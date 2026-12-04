# Fuse admin: design direction

**Modern dashboard.** Neutral zinc surfaces, a near-black primary, cards with soft borders, and one indigo
data colour. The shell follows the common modern-admin pattern: a light grouped sidebar with icons, a slim
top bar with breadcrumbs, search and a theme toggle, and content laid out in cards.

## Shell

- **Sidebar** (264px, `--side` surface): workspace block at the top (square "F" mark, site host), grouped
  navigation with an icon per item, current item shown with a filled `--hover` background and medium weight,
  and an account card pinned at the bottom (initials avatar, name, email). The account popover holds the
  theme switch (Light / Dark / System), Change password and Sign out.
- **Top bar** (56px, sticky, translucent): panel toggle (hides the sidebar on desktop, remembered in
  `localStorage` as `fuse-admin-sidebar`; opens the navigation sheet below 1024px), breadcrumbs, a search
  button that opens the command palette, and a light/dark toggle.
- **Command palette**: Ctrl+K / ⌘K or the search button. Filters every page the user can open, arrow keys move,
  Enter opens.

## Typography

System UI stack (Inter if installed, then SF Pro / Segoe UI / Roboto). IBM Plex Mono for ids, slugs and code.
Page titles 30px bold with tight tracking; card titles 16px semibold; body 14px; dense text 13px.
`--font-serif` is an alias of the sans stack so older `font-serif` classes render in the UI face.

## Colour

| Token | Light | Dark | Use |
|---|---|---|---|
| paper | `#FFFFFF` | `#09090B` | page background |
| side | `#FAFAFA` | `#0C0C0E` | sidebar, sign-in background |
| sheet | `#FFFFFF` | `#0F0F11` | cards, inputs, dialogs |
| hover | `#F4F4F5` | `#1C1C1F` | hover, current nav item, segmented controls |
| rule | `#E4E4E7` | `#27272A` | borders |
| ink / ink-muted | `#09090B` / `#71717A` | `#FAFAFA` / `#A1A1AA` | text |
| accent | `#18181B` | `#FAFAFA` | primary buttons, brand mark |
| brand | `#6366F1` | `#818CF8` | charts and data highlights only |

Status colours (success, warning, danger) appear as tinted pill badges with a shape glyph, never colour alone.
Chart palette for categories: indigo, sky, violet, teal, green, amber, pink, slate.

## Shape, depth, motion

- Radius: 8px controls, 12px cards and dialogs, full pills for status badges and switches.
- Cards carry a 1px border and a 1px shadow; menus, dialogs and toasts use the larger float shadow.
- Tables at 720px and up render as a bordered card with a tinted header row; below that they stack.
- Motion: 120ms hover/focus transitions and dialog/palette open. Everything respects `prefers-reduced-motion`.

## Dashboard

Real data only: stat cards (published, drafts, scheduled, active plugins), an activity area chart built from
the last 30 days of the audit log (latest 500 entries), a content-by-type donut, draft and scheduled lists,
site health and recent activity.

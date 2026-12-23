---
name: Adwaita Sound Architecture
colors:
  surface: '#131313'
  surface-dim: '#131313'
  surface-bright: '#393939'
  surface-container-lowest: '#0e0e0e'
  surface-container-low: '#1b1c1c'
  surface-container: '#1f2020'
  surface-container-high: '#2a2a2a'
  surface-container-highest: '#353535'
  on-surface: '#e4e2e1'
  on-surface-variant: '#c1c6d4'
  inverse-surface: '#e4e2e1'
  inverse-on-surface: '#303030'
  outline: '#8b919e'
  outline-variant: '#414752'
  surface-tint: '#a7c8ff'
  primary: '#a7c8ff'
  on-primary: '#003061'
  primary-container: '#4691f2'
  on-primary-container: '#002a55'
  inverse-primary: '#005eb2'
  secondary: '#aac7ff'
  on-secondary: '#002f65'
  secondary-container: '#0469cf'
  on-secondary-container: '#e5ecff'
  tertiary: '#a2c9ff'
  on-tertiary: '#00315b'
  tertiary-container: '#5593dd'
  on-tertiary-container: '#002b50'
  error: '#ffb4ab'
  on-error: '#690005'
  error-container: '#93000a'
  on-error-container: '#ffdad6'
  primary-fixed: '#d5e3ff'
  primary-fixed-dim: '#a7c8ff'
  on-primary-fixed: '#001b3c'
  on-primary-fixed-variant: '#004788'
  secondary-fixed: '#d7e3ff'
  secondary-fixed-dim: '#aac7ff'
  on-secondary-fixed: '#001b3e'
  on-secondary-fixed-variant: '#00458e'
  tertiary-fixed: '#d3e4ff'
  tertiary-fixed-dim: '#a2c9ff'
  on-tertiary-fixed: '#001c38'
  on-tertiary-fixed-variant: '#004881'
  background: '#131313'
  on-background: '#e4e2e1'
  surface-variant: '#353535'
typography:
  title-large:
    fontFamily: Inter
    fontSize: 32px
    fontWeight: '800'
    lineHeight: 40px
  title-large-mobile:
    fontFamily: Inter
    fontSize: 26px
    fontWeight: '800'
    lineHeight: 32px
  title-1:
    fontFamily: Inter
    fontSize: 22px
    fontWeight: '700'
    lineHeight: 28px
  title-2:
    fontFamily: Inter
    fontSize: 18px
    fontWeight: '700'
    lineHeight: 24px
  title-3:
    fontFamily: Inter
    fontSize: 15px
    fontWeight: '600'
    lineHeight: 20px
  title-4:
    fontFamily: Inter
    fontSize: 13px
    fontWeight: '700'
    lineHeight: 18px
  body:
    fontFamily: Inter
    fontSize: 14px
    fontWeight: '400'
    lineHeight: 20px
  body-medium:
    fontFamily: Inter
    fontSize: 14px
    fontWeight: '500'
    lineHeight: 20px
  dim-label:
    fontFamily: Inter
    fontSize: 13px
    fontWeight: '400'
    lineHeight: 18px
  caption:
    fontFamily: Inter
    fontSize: 11px
    fontWeight: '500'
    lineHeight: 14px
  numeric-mono:
    fontFamily: JetBrains Mono
    fontSize: 12px
    fontWeight: '500'
    lineHeight: 16px
rounded:
  sm: 0.25rem
  DEFAULT: 0.5rem
  md: 0.75rem
  lg: 1rem
  xl: 1.5rem
  full: 9999px
spacing:
  gutter: 1rem
  gutter-sm: 0.5rem
  gutter-lg: 1.5rem
  margin: 1.5rem
  margin-mobile: 0.75rem
  space-xs: 0.25rem
  space-sm: 0.5rem
  space-md: 0.75rem
  space-lg: 1rem
  space-xl: 1.5rem
  space-xxl: 2rem
---

## Brand & Style

The design system embodies the design philosophy of the modern GNOME desktop environment and the Libadwaita platform library, tailored specifically for high-fidelity audio consumption on Fedora Workstation. The UI balances technical precision with tactile, focused media playback.

The target audience comprises Linux enthusiasts, audiophiles, and everyday Fedora users who prioritize native visual integration, purposeful minimalism, and responsive content scaling. The interface must evoke reliability, deep immersion, and desktop harmony—fitting seamlessly alongside core GNOME applications like Core Podcasts, Amberol, and GNOME Music while offering the robust utility required of a primary audio workstation.

### Visual Style
- **Libadwaita Material Realism:** Clean, layered dark surfaces built from subtle tonal variation rather than heavy drop shadows.
- **Adaptive GNOME HIG Patterns:** Structural use of `AdwHeaderBar`, `AdwViewSwitcher`, `AdwClamp`, and `AdwNavigationSplitView` patterns, creating structural continuity across variable viewport widths.
- **Precision Restraint:** Chromeless audio controls with pill-shaped active targets, focused micro-interactions, and clear separation between metadata, controls, and library views.

## Colors

The palette directly adopts the modern GNOME/Adwaita HIG dark spectrum, optimized for Fedora's signature blue identity (`#3584e4`). The system defaults to dark mode, matching modern desktop media consumption paradigms.

### Color Roles & Semantics
- **Window Base (`window-bg-color`):** `#242424` for main application structural windows and toolbars.
- **View Surface (`view-bg-color`):** `#1e1e1e` for content panes, primary track lists, and deep playback surfaces.
- **Card / Raised Surface (`card-bg-color`):** `#2e2e2e` for elevated grouped rows, list clamps, and floating player modules.
- **Primary Accent (`accent-bg-color`):** `#3584e4` (Fedora Blue) applied to playback playheads, scrubbers, volume sliders, and `suggested-action` triggers.
- **Accent Hover / Active (`accent-active`):** `#1c71d8` for pressed states, with `#62a0ea` for soft selection backdrops and subtle focus rings.
- **Borders & Dividers:** Subtle translucent strokes (`rgba(255, 255, 255, 0.08)`) or `#383838` to separate list tiles without adding visual clutter.
- **Text & Foreground:** 
  - Standard text: `#ffffff`
  - Secondary / Dim text (`dim-label`): `#9a9996`
  - Subtle disabled text: `#5e5c64`
- **Destructive Action:** `#e01b24` for delete or clear queue operations.
- **Success / Playback Active:** `#33d17a` for status indicators and high-res audio playback tags.

## Typography

The typographic hierarchy aligns with GNOME Human Interface Guidelines while leveraging Inter for crisp rendering at both default and HiDPI displays. Monospaced track durations and bitrates utilize JetBrains Mono to avoid layout jitter during active time tracking.

### Hierarchy & Usage
- **Title Large:** Album hero titles and dedicated artist showcase headers. Collapses smoothly on smaller viewports.
- **Title 1 & 2:** Top-level navigation views (`AdwViewSwitcher` targets, Library categories, Playlists).
- **Title 3:** Now Playing primary track titles and modal headings.
- **Title 4 & Caption:** Group row subtitles, codec badges (FLAC, 24-bit/96kHz), and section headers (e.g., "UP NEXT").
- **Body & Body Medium:** Standard list items, album grid titles, and contextual action menus.
- **Dim Label:** Subordinate metadata (artist name, album title, release year). Rendered using `#9a9996`.
- **Numeric Mono:** Track elapsed time, total duration, and volume percentage readouts.

## Layout & Spacing

Layout adheres to Libadwaita container paradigms using structural wrappers (`AdwClamp`, `AdwHeaderBar`, and `AdwNavigationSplitView`).

### Responsive Adaptation
- **Desktop (>1024px):** Dual-pane layout via `AdwNavigationSplitView`. Sidebar occupies 260px fixed width with standard 16px (`space-lg`) internal element gutters. Main view features an `AdwClamp` with maximum content width of 1100px.
- **Tablet (600px - 1024px):** Sidebar converts to an overlay or collapsible pane; library switches from multi-column grid to compact card/list hybrids.
- **Mobile (<600px):** Single-column stacked mode. Header bars truncate labels gracefully. Bottom playback control shrinks to a persistent floating compact pill bar (`margin-mobile` offset).

### Spacing Constraints
- Padding inside cards and boxed lists strictly adheres to `space-md` (12px) or `space-lg` (16px).
- Audio controls use fixed 8px gaps (`space-sm`) between secondary modifiers and 16px gaps (`space-lg`) flanking the primary play/pause node.

## Elevation & Depth

Libadwaita explicitly departs from dramatic drop shadows, favoring tonal layering and crisp edge highlights. Depth establishes structural hierarchy across three distinct tiers:

1. **Window Canvas (Base Tier):** `#242424` or `#1e1e1e` defines the bottommost container, providing neutral canvas grounding.
2. **Boxed Lists & Groups (Surface Tier):** Card and list rows sit on `#2a2a2a` or `#2e2e2e`, bounded by a 1px solid hairline stroke of `rgba(255, 255, 255, 0.08)`.
3. **Overlays & Dialogs (Floating Tier):** Floating player panels, context menus (`GtkPopover`), and modal preferences utilize `#303030` backed by an ultra-soft ambient shadow (`0 4px 16px rgba(0, 0, 0, 0.35)`) and a 1px interior highlight stroke (`rgba(255, 255, 255, 0.1)`) at the top edge.

Header bars stay planar with the canvas, using a bottom border of `rgba(255, 255, 255, 0.08)` to mark the transition to content views.

## Shapes

The interface embraces modern GNOME curvature standards, balancing comfortable geometry with ergonomic density.

### Corner Radius Standards
- **Standard Controls & Text Fields:** 8px (`0.5rem`) corner rounding for entry boxes, volume containers, and standard button types.
- **Cards & Boxed Lists:** 12px corner rounding applied to aggregate list containers and album artwork presentation.
- **Pill Elements:** Fully rounded (500px radius / `rounded-full`) for audio playback controls, tag chips, and the `suggested-action` play/pause button.
- **Window Surfaces:** Top corners have 12px rounding under non-maximized states, conforming to native desktop decoration standards.

## Components

### Header Bar (`AdwHeaderBar`)
- Flat background matching `#242424` with title centering. Window control buttons (close/minimize) anchored to system window boundaries.
- Houses navigation breadcrumbs, view toggle pills (`AdwViewSwitcher`), search triggers, and the primary application menu.

### Buttons & Suggested Actions
- **Standard Buttons:** Subdued `#323232` background with white text and `rgba(255, 255, 255, 0.08)` border. Subtle hover lightening to `#3a3a3a`.
- **Suggested Action (`.suggested-action`):** Accent fill using Fedora blue (`#3584e4`), white icon/typography, darkening to `#1c71d8` on click. Applied directly to primary Play/Pause toggles and queue actions.
- **Flat/Chromeless Buttons:** Transparent backgrounds used for playlist shuffle, repeat, and queue navigation buttons with `#9a9996` idle color, changing to `#ffffff` on hover.

### Boxed Lists (`GtkListBox` with `.boxed-list`)
- Grouped list rows in `#2e2e2e` with rounded 12px outer boundaries.
- Inter-row separators consist of 1px lines using `rgba(255, 255, 255, 0.06)`.
- Track rows contain track number, title with dim-label subtitle, duration in `numeric-mono`, and trailing options menu.

### Sliders (`GtkScale`)
- Audio seeker and volume rails use a 4px tall groove in `#383838`.
- Progress fill uses `#3584e4`.
- Slider knob is a 14px white circle, expanding to 16px with an accent blue focus ring on hover/scrub.

### Audio Player Pill / Deck
- Floating playback capsule centered at viewport bottom or docked into the main split view.
- Features embedded 48x48px album art with 6px border radius, track metadata layout, compact playhead slider, and pill-shaped playback toggles.

### Status Badges & Chips
- Compact pills using `caption` styling with background `#383838` and text `#9a9996`.
- High-res audio indicators (e.g., "LOSSLESS", "24/96 FLAC") adopt `#3584e4` at 15% opacity with bright Fedora blue text.
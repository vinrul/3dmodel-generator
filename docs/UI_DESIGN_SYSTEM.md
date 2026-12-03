# HumanForge — UI Design System & Custom Widget Specification (`hf_ui`)

> **Goal**: Eliminate the generic/utilitarian look of default `egui` and deliver a crisp, modern **"Dark Studio Pro"** desktop interface inspired by **Blender 4.x, Unreal Engine 5, and Figma** — built 100% in pure Rust over `egui = "0.31"` (`bevy_egui = "0.33"`).

---

## 1. Golden UI Rules (Mandatory for DeepSeek 4.1)

1. **NO RAW EGUI WIDGETS IN FEATURE PANELS**:
   - Panels (`ProfilePanel`, `FacePanel`, `HairPanel`, `BodyPanel`, `WardrobePanel`, `LogoPanel`, `AnimationBar`, `ExportModal`) MUST NOT call `egui::Slider`, `egui::DragValue`, `egui::ComboBox`, `egui::ColorPicker`, or raw `ui.selectable_label` directly.
   - Every control MUST go through `hf_ui::widgets::*`.
2. **NO HARDCODED HEX COLORS OR MAGIC SIZES IN PANELS**:
   - All colors, corner radii, spacing, and typography sizes come from `ThemeTokens` (loaded from `assets/theme/theme.json` with compiled fallback defaults, acting as CSS custom properties).
3. **CUSTOM PAINTING OVER DEFAULT SKINS**:
   - Every custom widget uses `ui.allocate_exact_size(...)` + `ui.painter()` for crisp borders, rounded fills, hover/active state transitions (via `ctx.animate_bool(...)`), focus rings, and clean shadows.
4. **TABULAR MONOSPACE FOR NUMBERS**:
   - All numeric readouts (Age, Scale, UV Offset, Polycount, FPS, Timecode) MUST render using `FontFamily::Name("mono")` so digits never jitter horizontally while dragging sliders.

---

## 2. CSS-Like Theme Tokens (`assets/theme/theme.json`)

`hf_ui::theme::ThemeTokens` deserializes from `assets/theme/theme.json` (allowing live theme customization similar to CSS variables):

```json
{
  "colors": {
    "bg_viewport_top": "#181C24",
    "bg_viewport_bottom": "#0E1015",
    "bg_rail": "#13161C",
    "bg_panel": "#1A1E26",
    "bg_card": "#212631",
    "bg_input": "#151820",
    "bg_surface_hover": "#2A303E",
    "bg_surface_active": "#323A4C",
    "border_subtle": "#2B3140",
    "border_strong": "#3B4357",
    "accent_primary": "#4F8CFF",
    "accent_hover": "#6DA1FF",
    "accent_pressed": "#3A74E6",
    "accent_muted": "#233554",
    "success": "#34D399",
    "warning": "#FBBF24",
    "danger": "#F87171",
    "text_primary": "#F1F5F9",
    "text_secondary": "#94A3B8",
    "text_muted": "#64748B"
  },
  "radii": {
    "xs": 4.0,
    "sm": 6.0,
    "md": 10.0,
    "lg": 14.0,
    "pill": 999.0
  },
  "spacing": {
    "xs": 4.0,
    "sm": 8.0,
    "md": 12.0,
    "lg": 16.0,
    "section_gap": 14.0
  },
  "layout": {
    "topbar_height": 46.0,
    "nav_rail_width": 64.0,
    "inspector_width": 336.0,
    "timeline_height": 52.0,
    "control_height": 30.0
  }
}
```

### Typography & Icons
- Bundle / load fonts at startup in `hf_ui::theme::apply_theme(ctx, &tokens)`:
  - **Proportional (Default UI)**: `Inter-Regular.ttf` / `Inter-SemiBold.ttf` (fallback gracefully to system `Segoe UI` if font asset missing in dev).
  - **Monospace (`"mono"`)**: `JetBrainsMono-Medium.ttf` (fallback to `Consolas`).
  - **Icons**: Vector-painted custom icon helpers in `hf_ui::icons` (crisp 16px–20px vector paths drawn directly with `egui::Painter` for chevrons `▲`/`▼`/`▾`, play/pause, undo/redo, upload, eye visibility, trash, reset, camera, wireframe, bones, export, user, face, hair, body, shirt, hat, badge) so icons NEVER render as broken tofu boxes (`□`) even without external icon font files!

---

## 3. Custom Widget Library Specification (`hf_ui/src/widgets/`)

Every widget returns `WidgetResponse { changed: bool, committed: bool }`, where `committed == true` triggers an Undo snapshot in `HistoryStack`.

### 3.1 `hf_stepper` — Custom Numeric Spinner (With Explicit `▲` / `▼` Buttons)
**Solves**: Default `egui::DragValue` lacks visible up/down increment buttons.

- **Layout (`height = 30px`, rounded `6px`, bg `bg_input`, border `border_subtle` -> `accent_primary` on focus)**:
  ```text
  +-------------------------------+-----+
  |   25.0  thn                   |  ▲  |  <- Upper half button (+step)
  |  (editable / drag / scroll)   +-----+
  |                               |  ▼  |  <- Lower half button (-step)
  +-------------------------------+-----+
  ```
- **Visual Details**:
  - Left value area (`flex`): Monospace number + subtle muted unit suffix (e.g., `thn`, `°`, `%`, `m`).
  - Right button column (`width = 22px`, separated by 1px `border_subtle` hairline):
    - Top half (`15px`): Crisp vector triangle `▲`. Highlights to `bg_surface_hover` on hover and `accent_primary` on press.
    - Bottom half (`15px`): Crisp vector triangle `▼`. Same hover/press feedback.
- **Interactions**:
  - Click `▲` / `▼`: increments/decrements by `step` (hold >350ms for smooth auto-repeat every 60ms).
  - Hold `Shift` while clicking `▲`/`▼` or dragging: `0.1x` fine step; hold `Ctrl`: `5x` coarse step.
  - Click value area: enters inline text edit mode (`Enter` commits, `Esc` cancels).
  - Horizontal drag on value area OR mouse wheel while hovered: smooth adjustment.
  - Right-click or double-click on label: resets to `default_value`.
- **Signature**:
  ```rust
  pub struct StepperConfig<'a> {
      pub label: Option<&'a str>,
      pub range: std::ops::RangeInclusive<f32>,
      pub step: f32,
      pub default_value: f32,
      pub suffix: &'a str,
      pub decimals: usize,
  }
  pub fn hf_stepper(ui: &mut egui::Ui, theme: &ThemeTokens, value: &mut f32, cfg: StepperConfig) -> WidgetResponse
  ```

### 3.2 `hf_slider` — Pro Studio Slider (With Integrated Value Display & Reset)
- **Layout (`total height = 44px`)**:
  - **Row 1**: Left = `label` (`12.5px`, `text_secondary`); Right = compact inline numeric readout/mini-stepper (`mono`, `12px`, clickable to type exact value) + subtle reset dot if `value != default`.
  - **Row 2**: Sleek track (`height = 5px`, `radii.pill`, bg `bg_input`), active filled bar from left (or from center `0.0` for bipolar sliders `-1.0..=1.0`!) in `accent_primary`, tiny vertical tick at `default_value`, and circular thumb (`diameter = 14px` normal -> `16px` hovered, white center + `2px` `accent_primary` ring + subtle drop shadow).
- **Interactions**:
  - Smooth drag with `Shift` precision mode.
  - Double-click track/thumb resets to `default_value`.
  - `committed = true` when drag stops or inline edit completes.

### 3.3 `hf_dropdown` — Custom Studio ComboBox / Select
- **Trigger Button (`height = 32px`, `radii.sm`, bg `bg_input`, border `border_subtle`)**:
  - Left: Optional `12×12` rounded color swatch or category icon.
  - Middle: Selected label (`text_primary`, truncated gracefully).
  - Right: Animated vector chevron `▾` (rotates 180° when open).
- **Popup Menu (`egui::Area` / popup overlay)**:
  - Rounded card (`radii.md`), `bg_card`, `1px` `border_strong`, soft drop shadow.
  - Optional **Search Input** automatically shown when `items.len() > 6`.
  - Each item row (`height = 30px`, rounded `radii.xs`): hover fill `bg_surface_hover`, selected state shows `accent_muted` fill + `accent_primary` left indicator bar (3px) + checkmark icon.
- **Keyboard support**: `Up`/`Down` to navigate, `Enter` to select, `Esc` to close.

### 3.4 `hf_segmented` — Pill Segmented Control
- Rounded container (`bg_input`, `padding = 3px`, `radii.sm`, `height = 32px`).
- Equal-width segments; active segment renders with smooth pill background (`accent_primary` or `bg_surface_active` with top highlight border) and bold `text_primary`.
- Used for: **Gender (`Cowok` | `Cewek`)**, **Viewport Shading (`Solid` | `Wire` | `Rig`)**, **Decal Mode (`Texture` | `3D Badge`)**.

### 3.5 `hf_asset_card_grid` — Visual Thumbnail Card Selector
- Responsive 2-column or 3-column grid inside Inspector for **Rambut, Bentuk Wajah, Baju, Celana, Sepatu, Topi, Aksesoris, Preset Instansi**.
- Each card (`height = 74px`, `radii.md`, `bg_card`):
  - Top area: Clean stylized silhouette vector preview / thumbnail texture + badge tag (`GLB` if loaded from external modular template, subtle dot if procedural).
  - Bottom area: Centered concise label (`11.5px`).
  - Selected card: `2px` `accent_primary` border + soft `accent_muted` tint.

### 3.6 `hf_color_swatch` — Curated Palette + Custom Color Popover
- Displays a neat horizontal row of circular/rounded-square curated color chips (e.g. 8 skin tones, or official TNI/ASN/Polri/Civilian fabric colors) + a rainbow/plus chip at the end.
- Clicking the `+` chip opens a clean floating popover with HSV square, Hue bar, and Hex `#RRGGBB` text input.

### 3.7 `hf_decal_canvas` — Interactive 2D Logo Placement Pad (For Custom Logos)
- Dedicated `220×180px` interactive dark grid canvas inside the **Logo & Atribut** tab.
- Draws a subtle wireframe outline of the selected `DecalZone` (e.g., Dada Kiri / Punggung / Lengan / Topi) + center crosshair guides.
- Renders the user's uploaded PNG logo inside the canvas with live transform (`offset_x`, `offset_y`, `scale`, `rotation_deg`, `opacity`).
- **Direct Manipulation**:
  - Drag inside canvas -> updates `offset_x` / `offset_y` smoothly in real time (synced immediately to 3D character texture!).
  - Scroll over canvas -> adjusts `scale`.
  - Below canvas: paired `hf_stepper` & `hf_slider` controls for precision X, Y, Scale, Rotation, Opacity.

### 3.8 Layout Helpers (`hf_section_card`, `hf_button`, `hf_toast`)
- **`hf_section_card`**: Collapsible card group (`bg_card`, `radii.md`, `1px` `border_subtle`, `padding = 12px`) with animated collapse chevron and optional quick-reset button in header.
- **`hf_button`**: Variants `Primary` (`accent_primary`), `Secondary` (`bg_card` + border), `Ghost` (transparent), `Danger` (`danger` tint).
- **`hf_toast`**: Non-blocking bottom-right notification pill (e.g. `"Exported character.glb (2.4k tris)"` or `"Blender tidak ditemukan — atur path di Settings"`).

---

## 4. Application Shell & Viewport UX

### 4.1 Four-Region Studio Layout
1. **Top Bar (`46px`, `bg_rail`, bottom `1px` border)**:
   - Left: HumanForge badge + active project name + orange unsaved dot (`•` when `has_unsaved_changes == true`) + `File` menu (`New`, `Open .hforge.json (Ctrl+O)`, `Recent Projects ▸`, `Save (Ctrl+S)`, `Save As (Ctrl+Shift+S)`, `Settings / Blender Path`).
   - Center-Left: **Generator Switcher** (`hf_dropdown` / pill — currently `Human` active, architected to list future `Animal`, `Building`, `Prop` generators from `GeneratorRegistry`) + Quick **Preset Instansi** `hf_dropdown` (`Sipil`, `ASN Khaki`, `ASN Korpri`, `TNI AD PDL`, `Polri PDH`) + `Randomize` icon button.
   - Center-Right: Quick **`Save`** icon button + `Undo` (`Ctrl+Z`) & `Redo` (`Ctrl+Y`) icon buttons with disabled styling when stack empty.
   - Right: Prominent Primary **`Export ▾`** button opening the Export Dialog (`.glb`, `.fbx`, `.blend`).
2. **Unsaved Changes Modal & Session Recovery Banner**:
   - **Exit / New / Open Guard**: If `has_unsaved_changes == true`, display a clean dark modal (`bg_card`, backdrop dim) asking *"Simpan perubahan sebelum keluar?"* with `[Simpan]`, `[Keluar Tanpa Simpan]`, and `[Batal]`.
   - **Startup Recovery Banner**: If an auto-save snapshot (`autosave.hforge.json`) exists from an unclosed session, show a sleek dismissible floating banner at the top of the viewport: *"Sesi terakhir ditemukan — [Lanjutkan Pekerjaan] [Abaikan]"*.
3. **Left Navigation Icon Rail (`64px`, `bg_rail`, right `1px` border)**:
   - Dynamically populated by the active generator (for `Human`, renders 7 vertical icon tabs with 1-word micro-labels `10px` and left `3px` accent indicator bar when active):
     1. `Profil` (Gender, Umur 2–85, Warna Kulit, Tinggi)
     2. `Wajah` (Kepala, Mata, Alis, Hidung, Kuping, Mulut)
     3. `Rambut` (Gaya Rambut, Warna, Uban, Kumis/Jenggot)
     4. `Badan` (Proporsi Leher, Bahu, Berat, Otot, Pinggul, Tangan, Kaki, Postur)
     5. `Pakaian` (Baju, Pola/Motif, Celana/Rok, Sepatu, Preset Instansi)
     6. `Topi+` (Topi/Baret/Peci/Helm & Aksesoris)
     7. `Logo` (Upload PNG/JPG, Daftar Layer Logo, 2D Decal Canvas, Mode Texture/3D Badge)
4. **Center 3D Viewport (>70% screen area)**:
   - **Floating Top-Left Stats Pill** (semi-transparent dark glass): `Human • Tris: 2,480 • Bones: 26 • Age: 30 thn`.
   - **Floating Top-Right Viewport Toolbar**:
     - Shading `hf_segmented`: `Solid` | `Wire` | `Bones`
     - Camera focus shortcuts: `Full` (`1`), `Wajah` (`2`), `Baju/Logo` (`3`), `Turntable` toggle, `Grid` toggle.
   - **Camera Controls**:
     - Left-drag on viewport = Orbit around target (strictly ignored when pointer is over any `egui` UI panel via `ctx.wants_pointer_input()`).
     - Right-drag / Middle-drag = Pan.
     - Scroll wheel = Smooth damped zoom.
5. **Right Contextual Inspector (`336px`, `bg_panel`, collapsible)**:
   - Smooth vertical scroll area containing `hf_section_card` groups for the active Left Rail tab.
6. **Bottom Animation Bar (`52px`, `bg_rail`, top `1px` border)**:
   - Automatically shown when active `BuiltModel.skeleton.is_some()` (hidden cleanly for future static generators like `Building`).
   - Left: Play/Pause circular accent button + Stop/Reset Pose button.
   - Clip Selector: `hf_dropdown` (`T-Pose`, `Idle`, `Walk`, `Run`, `Salute`, `Wave`, `Sit`).
   - Speed Control: `hf_stepper` (`0.1x ..= 3.0x`, step `0.1`, buttons `▲`/`▼`).
   - Center-Right: Sleek timeline scrubber slider + monospace timecode (`0.42s / 1.20s`).

# IDBX

Desktop financial and operational data workbench in Rust featuring an **Obsidian & Slate Glass** aesthetic, embedded SQLite storage (`idbx.db`), a monochrome fade-in Loading startup sequence, real CSV/JSON/SQLite import & export, Excel-style inline grid editing, and live-reloaded theme tokens.

### Screenshots

| Obsidian & Slate Glass | Slate Glass & SQL Plan |
| :---: | :---: |
| ![Obsidian & Slate Glass Workspace](assets/idbx-obsidian-workspace.jpg) | ![Slate Glass SQL Plan](assets/idbx-slate-sql-plan.jpg) |

| New Table Builder | Monochrome Startup |
| :---: | :---: |
| ![Create New Table Modal](assets/idbx-new-table-modal.jpg) | ![Monochrome Startup Loading](assets/idbx-startup-loading.jpg) |

---

## Framework & Installed Engine

IDBX uses **`eframe` / `egui` `0.38.0`** with the **`glow`** OpenGL backend (`default-features = false`, `features = ["glow", "default_fonts", "system_fonts"]`), paired with:

- **`rusqlite` `0.44.0` (`bundled`)**: Embedded SQLite 3 database engine compiled statically with zero external driver setup.
- **`csv` `1.4.0`**: Streaming RFC-4180 CSV parser and writer with automatic column type inference.
- **`rfd` `0.18.0`**: Native OS open/save file dialogs for CSV, JSON, and SQLite database files.

### Why `eframe` / `egui`

- **Custom GPU-accelerated painter primitives**: Direct access to `egui::Painter`, `epaint::Mesh`, `RectShape` with `blur_width`, and `Shadow` enables multi-pass frosted glass surfaces, sRGB gradient meshes, extruded neumorphic buttons, crisp 1.5 px vector icons, and white corner-bracket selection handles.
- **Deterministic headless testing**: `egui::Context::run_ui` drives full frame renders, splash transitions, modal builders, keyboard shortcuts, inline cell editing, sorting, multi-row selection, narrow viewports (`1024x680`), and live theme reloads without opening an OS window.

---

## Startup, Persistence & Data Architecture

### 1. Monochrome Fade-In Loading Sequence (`src/ui/startup.rs`)
- Every launch begins directly in `StartupPhase::Loading` against a full-bleed black-and-greyish atmospheric gradient backdrop (`#050608` -> `#14161B` -> `#22252D` with soft blurred blooms and radial mesh halos, no card box or border).
- Smoothly fades in over `750 ms` (cubic ease-out opacity and subtle vertical drift) and animates across `3200 ms` before transitioning to `StartupPhase::Ready`, rendering a centered compact horizontal track (`220..=400 px`) with `45°` `/` end caps, a filled segment up to the moving `45°` `/` tip marker and vertical stem, a tracking `XX%` + `REMAINING` countdown above the stem, and an interactive `X CANCEL` button tucked below the left end cap.
- Allows skipping directly to `Ready` at any time via `Escape`, `Enter`, `Space`, or clicking `X CANCEL`, cleanly consuming startup keystrokes so nothing leaks into frame 1 of the workspace.

### 2. Optional SQL & Embedded Persistence (`src/data/sqlite.rs`, `src/data/memory.rs`, `src/main.rs`)
- **Zero external SQL setup**: IDBX compiles `rusqlite` (`bundled`) statically—no external SQL server, ODBC driver, or CLI installation is required to build, test, or run.
- **SQL is optional at query time**: The top command bar (`Ask IDBX or type SQL...`) and inline table filter bar support plain free-text substring filtering (`Cloud Infra`, `Helios`) alongside optional structured SQL clauses (`SELECT`, `FROM`, `WHERE`, `ORDER BY`, `LIMIT`, `AND`/`OR`/`NOT`, `LIKE`, `CONTAINS`, `IS [NOT] NULL`).
- On launch, `src/main.rs` opens `SqliteDataSource::open("idbx.db")`, starting with an empty workspace on first run (no hardcoded mock data or sample recent queries) and persisting created tables, added columns, inserted rows, and inline cell edits across restarts.
- Internal table and column type metadata (`Text`, `Integer`, `Float`, `AmountCents`, `Boolean`, `Timestamp`) are stored in `_idbx_meta_datasets` and `_idbx_meta_columns` (filtered from user table listings), while `SqliteDataSource::open_external` inspects arbitrary `.db`/`.sqlite` files via `PRAGMA table_info` with `WITHOUT ROWID` read fallback.

### 3. `DataSource` Trait & Custom Backend Wiring (`src/data/model.rs`, `src/app.rs`)
Both `SqliteDataSource` and `InMemoryDataSource` (SQL-free in-memory backend) implement the shared `DataSource` trait:
- Read & query: `list_datasets`, `schema`, `query`, `summary`
- Schema & row mutations: `create_table`, `add_column`, `insert_row`, `update_cell`, `delete_rows`, `replace_or_import_table`

Wire any `Box<dyn DataSource>` directly into `IdbxApp`:
```rust
let watcher = ThemeWatcher::with_fallback("theme.toml", Duration::from_millis(250), ThemeConfig::default())?;
let app = IdbxApp::new(watcher, Box::new(InMemoryDataSource::new_empty()))?;
```
For headless testing without splash delay, construct via `IdbxApp::new_headless_with_source(Box::new(source))`.

### 4. Excel-Style UI Editor & Import/Export (`src/ui/table_builder.rs`, `src/ui/data_table.rs`, `src/data/io.rs`)
- **Empty Workspace Onboarding**: When no tables exist, the main table card presents `+ Create New Table`, `Import CSV / JSON`, and `Open SQLite (.db)`.
- **New Table Builder (`⌘ N` / `+ New Table`)**: Modal dialog (`egui::Modal`) to define table name, optional description, and dynamic typed fields (`Text`, `Integer`, `Float`, `Amount ($)`, `Boolean`, `Timestamp`, nullable toggle).
- **Excel Grid Toolbar & Inline Editing**:
  - Toolbar actions: `+ Add Row` (auto-increments `INTEGER PRIMARY KEY`), `+ Add Column` (inline schema strip), `Delete (N)` (deletes checked rows), `Import Data`, and `Export CSV`.
  - Cell selection & editing: Single-click selects a cell (`1.5px` accent focus outline); double-click, clicking an already-selected cell, or pressing `Enter`/`F2` opens inline `TextEdit` inside the cell.
  - Navigation: `Tab` commits and moves to the next column, `Shift+Tab` commits and moves to the previous column, `Enter` commits and moves down one row, `Escape` cancels, and focus loss commits. Invalid typed input keeps the editor open with a red outline and inline error strip without corrupting SQLite.
- **CSV / JSON Import & Export**:
  - Imports `.csv` and `.json` (both JSON arrays of objects and IDBX `QueryResult` exports) with automatic identifier sanitization and column type inference (`AmountCents`, `Timestamp`, `Boolean`, `Integer`, `Float`, `Text`).
  - Exports visible or checked rows via `export_csv_to_path` and `export_json_to_path`.

---

## Project Structure

```text
IDBX/
├── Cargo.toml
├── theme.toml                     # Default "Obsidian & Slate Glass" theme configuration
├── themes/
│   └── slate_glass.json           # Alternate "Slate Glass" JSON preset
├── src/
│   ├── lib.rs                     # Library module exports
│   ├── main.rs                    # eframe Glow native launcher backed by idbx.db
│   ├── app.rs                     # IdbxApp state machine, shortcuts, Excel edit & IO wiring
│   ├── error.rs                   # Typed IdbxError enum (thiserror)
│   ├── data/
│   │   ├── mod.rs
│   │   ├── model.rs               # DataSource trait, QueryPlan, CellValue, amount/timestamp helpers
│   │   ├── sqlite.rs              # SqliteDataSource (idbx.db + external .db + SQL compilation)
│   │   ├── io.rs                  # CSV/JSON import with type inference & CSV/JSON export
│   │   ├── memory.rs              # InMemoryDataSource with full CRUD parity
│   │   └── query.rs               # SQL & free-text QueryParser (SELECT/FROM/WHERE/ORDER BY/LIMIT)
│   ├── theme/
│   │   ├── mod.rs
│   │   ├── schema.rs              # TOML/JSON schema, validation, defaults
│   │   ├── resolved.rs            # ResolvedTheme, Color32/CornerRadius/Shadow/Spacing tokens
│   │   └── loader.rs              # ThemeLoader and polling ThemeWatcher with error retention
│   └── ui/
│       ├── mod.rs                 # RailTab, GlassSegment, SelectAllState, EditMove, UiAction
│       ├── startup.rs             # Monochrome fade-in Loading -> Ready startup screen
│       ├── table_builder.rs       # NewTableDraft modal UI (egui::Modal)
│       ├── icons.rs               # 1.5px procedural outline icons, IDBX wordmark, 6-hex logo
│       ├── theme_bridge.rs        # Font/Visuals binding + shared glass/gradient/button/badge primitives
│       ├── sidebar.rs             # Charcoal left sidebar (+ New Table, Import, Open .db, Tables, Recents)
│       ├── command_bar.rs         # Top 6-hex emblem, SQL/search well, Cmd+K badge, glass toggle
│       ├── rail.rs                # Floating pill vertical rail with extruded active neumorphic buttons
│       ├── data_table.rs          # Empty onboarding, Excel toolbar, inline editor, checkboxes, sorting
│       └── glass_card.rs          # Frosted glassmorphism inspector (Overview, SQL Plan, Theme, Export/Import)
└── tests/
    ├── data_tests.rs              # Parser, typed comparison, sorting, and data source unit tests
    ├── sqlite_tests.rs            # SQLite persistence, CRUD, external .db, WITHOUT ROWID, model tests
    ├── io_tests.rs                # CSV/JSON import type inference, sanitization, and export round-trip tests
    ├── theme_tests.rs             # Schema validation, hex RGBA, density, and ThemeWatcher tests
    ├── app_workflow_tests.rs      # Splash transitions, table builder, inline editing, SQLite/IO workflows
    └── ui_integration_tests.rs    # Headless egui::Context::run_ui layout, theme, and query tests
```

---

## Installation, Running & Testing

### Prerequisites & Installation
- **Rust toolchain** (edition `2024`, stable Cargo + `rustc`). No external SQL database or system SQLite library is required.

```powershell
# Clone / enter workspace and install binary into Cargo's bin directory
cargo install --path .

# Or build the optimized release binary at target\release\idbx.exe
cargo build --release
```

### Commands

```powershell
# Launch the desktop application (creates/opens idbx.db in the working directory)
cargo run

# Run all unit and headless UI integration tests
cargo test

# Run Clippy static analysis across all targets
cargo clippy --all-targets -- -D warnings
```

### Keyboard Shortcuts

- `Cmd+K` / `Ctrl+K`: Focus the top command bar (`Ask IDBX or type SQL...`).
- `Cmd+N` / `Ctrl+N`: Open the **Create New Table** modal builder.
- `Enter` / `F2` (on a selected grid cell): Start inline cell editing.
- `Tab` / `Shift+Tab` (while editing a cell): Commit and move to next / previous column.
- `Enter` (while editing a cell): Commit and move down to the next row.
- `Escape` (while editing a cell): Cancel cell edit without modifying SQLite.

---

## Theme Configuration & Live Reload

IDBX loads `theme.toml` at startup via `ThemeWatcher::with_fallback` and polls for file modification updates every 250 ms. When a valid edit is saved to `theme.toml` (or switched to `themes/slate_glass.json`), the new colors, opacity, blur, radii, fonts, and spacing apply immediately. If a saved file has syntax or validation errors, `ThemeWatcher` retains the last valid `ResolvedTheme` and surfaces the error inline without crashing.

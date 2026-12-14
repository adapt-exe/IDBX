use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use egui::{Color32, Context, Event, Key, Modifiers, Pos2, RawInput, Rect, Vec2};

use idbx::app::IdbxApp;
use idbx::data::{CellValue, InMemoryDataSource, SortDirection};
use idbx::theme::{DensityPreset, ThemeConfig, ThemeLoader, ThemeWatcher};
use idbx::ui::{ActiveSidebarItem, GlassSegment, RailTab, SelectAllState, UiAction};

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("{prefix}_{}_{}", std::process::id(), nanos));
        fs::create_dir_all(&dir).unwrap();
        Self { path: dir }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn run_frame_with_events(
    ctx: &Context,
    app: &mut IdbxApp,
    size: Vec2,
    events: Vec<Event>,
) -> egui::FullOutput {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        events,
        focused: true,
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        app.render(ui);
    });
    output.textures_delta.clear();
    output
}

fn cmd_modifiers() -> Modifiers {
    Modifiers {
        ctrl: true,
        command: true,
        ..Default::default()
    }
}

fn key_press(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

fn key_release(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers,
    }
}

#[test]
fn initial_render_populates_default_state_and_shapes() {
    let ctx = Context::default();
    let mut app =
        IdbxApp::new_headless_with_source(Box::new(InMemoryDataSource::seeded_default())).unwrap();

    let output = run_frame_with_events(&ctx, &mut app, Vec2::new(1440.0, 900.0), Vec::new());

    assert!(!output.shapes.is_empty());
    assert_eq!(app.theme().name, "Obsidian & Slate Glass");
    assert_eq!(app.active_dataset(), Some("transactions"));
    assert_eq!(app.query_result().rows.len(), 18);
    assert_eq!(app.select_all_state(), SelectAllState::Unchecked);
    assert_eq!(app.active_sidebar_item(), &ActiveSidebarItem::NewQuery);
    assert_eq!(app.rail_tab(), RailTab::TableGrid);
    assert_eq!(app.glass_segment(), GlassSegment::Overview);
    assert!(app.glass_visible());
    assert!(!app.sidebar_collapsed());
    assert!(app.parse_error().is_none());
}

#[test]
fn cmd_k_focuses_command_bar_and_enter_executes_and_cmd_n_resets() {
    let ctx = Context::default();
    let mut app =
        IdbxApp::new_headless_with_source(Box::new(InMemoryDataSource::seeded_default())).unwrap();
    let size = Vec2::new(1440.0, 900.0);

    let _ = run_frame_with_events(&ctx, &mut app, size, Vec::new());

    app.dispatch(UiAction::ExecuteQuery(
        "SELECT code, name, balance FROM accounts ORDER BY balance DESC".to_owned(),
    ));
    app.dispatch(UiAction::SelectDataset("transactions".to_owned()));

    let cmd = cmd_modifiers();
    let _ = run_frame_with_events(
        &ctx,
        &mut app,
        size,
        vec![
            Event::ModifiersChanged(cmd),
            key_press(Key::K, cmd),
            key_release(Key::K, cmd),
            Event::ModifiersChanged(Modifiers::NONE),
        ],
    );
    assert!(ctx.memory(|m| m.has_focus(IdbxApp::command_bar_id())));

    let _ = run_frame_with_events(
        &ctx,
        &mut app,
        size,
        vec![Event::Text("WHERE category = 'Payroll'".to_owned())],
    );
    assert_eq!(app.query_input(), "WHERE category = 'Payroll'");

    let _ = run_frame_with_events(
        &ctx,
        &mut app,
        size,
        vec![
            key_press(Key::Enter, Modifiers::NONE),
            key_release(Key::Enter, Modifiers::NONE),
        ],
    );
    assert!(app.parse_error().is_none());
    assert_eq!(app.query_result().rows.len(), 2);
    assert_eq!(app.recent_queries()[0], "WHERE category = 'Payroll'");
    assert_eq!(
        app.active_sidebar_item(),
        &ActiveSidebarItem::RecentQuery(0)
    );

    app.dispatch(UiAction::SelectRecentQuery(1));
    let _ = run_frame_with_events(&ctx, &mut app, size, Vec::new());
    assert_eq!(app.active_dataset(), Some("accounts"));
    assert_eq!(app.query_result().rows.len(), 8);
    assert_eq!(
        app.active_sidebar_item(),
        &ActiveSidebarItem::RecentQuery(1)
    );

    app.dispatch(UiAction::NewQuery);
    let _ = run_frame_with_events(&ctx, &mut app, size, Vec::new());
    assert_eq!(app.query_input(), "");
    assert!(app.parse_error().is_none());
    assert_eq!(app.active_sidebar_item(), &ActiveSidebarItem::NewQuery);
    assert_eq!(app.query_result().rows.len(), 8);

    let _ = run_frame_with_events(
        &ctx,
        &mut app,
        size,
        vec![
            Event::ModifiersChanged(cmd),
            key_press(Key::N, cmd),
            key_release(Key::N, cmd),
            Event::ModifiersChanged(Modifiers::NONE),
        ],
    );
    assert!(app.is_table_builder_open());
    app.dispatch(UiAction::CloseNewTableBuilder);
    assert!(!app.is_table_builder_open());
}

#[test]
fn invalid_query_preserves_prior_rows_and_reports_parse_error() {
    let ctx = Context::default();
    let mut app =
        IdbxApp::new_headless_with_source(Box::new(InMemoryDataSource::seeded_default())).unwrap();
    let size = Vec2::new(1440.0, 900.0);

    app.dispatch(UiAction::ExecuteQuery("WHERE amount > 0".to_owned()));
    let _ = run_frame_with_events(&ctx, &mut app, size, Vec::new());
    assert_eq!(app.query_result().rows.len(), 7);
    assert!(app.parse_error().is_none());

    app.dispatch(UiAction::ExecuteQuery("SELECT * FROM".to_owned()));
    let _ = run_frame_with_events(&ctx, &mut app, size, Vec::new());

    assert!(app.parse_error().is_some());
    assert_eq!(app.query_input(), "SELECT * FROM");
    assert_eq!(app.query_result().rows.len(), 7);
}

#[test]
fn column_sort_cycles_asc_desc_none() {
    let ctx = Context::default();
    let mut app =
        IdbxApp::new_headless_with_source(Box::new(InMemoryDataSource::seeded_default())).unwrap();
    let size = Vec2::new(1440.0, 900.0);

    app.dispatch(UiAction::ToggleSortColumn("amount".to_owned()));
    let _ = run_frame_with_events(&ctx, &mut app, size, Vec::new());
    assert_eq!(
        app.active_plan().sort.as_ref().map(|s| s.direction),
        Some(SortDirection::Asc)
    );
    assert_eq!(
        app.query_result().rows[0].cells[5],
        CellValue::AmountCents(-1_940_000)
    );

    app.dispatch(UiAction::ToggleSortColumn("amount".to_owned()));
    let _ = run_frame_with_events(&ctx, &mut app, size, Vec::new());
    assert_eq!(
        app.active_plan().sort.as_ref().map(|s| s.direction),
        Some(SortDirection::Desc)
    );
    assert_eq!(
        app.query_result().rows[0].cells[5],
        CellValue::AmountCents(4_820_000)
    );

    app.dispatch(UiAction::ToggleSortColumn("amount".to_owned()));
    let _ = run_frame_with_events(&ctx, &mut app, size, Vec::new());
    assert!(app.active_plan().sort.is_none());
    assert_eq!(
        app.query_result().rows[0].cells[0],
        CellValue::Integer(1001)
    );
}

#[test]
fn three_state_checkbox_and_select_all_cycle() {
    let ctx = Context::default();
    let mut app =
        IdbxApp::new_headless_with_source(Box::new(InMemoryDataSource::seeded_default())).unwrap();
    let size = Vec2::new(1440.0, 900.0);

    let first_id = app.query_result().rows[0].id;
    assert_eq!(app.select_all_state(), SelectAllState::Unchecked);

    app.dispatch(UiAction::ToggleRowSelection(first_id));
    let _ = run_frame_with_events(&ctx, &mut app, size, Vec::new());
    assert_eq!(app.selected_rows().len(), 1);
    assert_eq!(app.select_all_state(), SelectAllState::Indeterminate);

    app.dispatch(UiAction::ToggleSelectAllVisible);
    let _ = run_frame_with_events(&ctx, &mut app, size, Vec::new());
    assert_eq!(app.selected_rows().len(), 18);
    assert_eq!(app.select_all_state(), SelectAllState::Checked);

    app.dispatch(UiAction::ToggleSelectAllVisible);
    let _ = run_frame_with_events(&ctx, &mut app, size, Vec::new());
    assert!(app.selected_rows().is_empty());
    assert_eq!(app.select_all_state(), SelectAllState::Unchecked);
}

#[test]
fn rail_segments_sidebar_collapse_dataset_switch_export_and_narrow_viewport() {
    let ctx = Context::default();
    let mut app =
        IdbxApp::new_headless_with_source(Box::new(InMemoryDataSource::seeded_default())).unwrap();

    app.dispatch(UiAction::SelectRailTab(RailTab::SqlConsole));
    assert_eq!(app.glass_segment(), GlassSegment::SqlPlan);
    assert!(app.glass_visible());

    app.dispatch(UiAction::SelectRailTab(RailTab::ThemeStudio));
    assert_eq!(app.glass_segment(), GlassSegment::ThemeTokens);

    app.dispatch(UiAction::SelectRailTab(RailTab::AnalyticsGlass));
    assert_eq!(app.glass_segment(), GlassSegment::Overview);

    app.dispatch(UiAction::SelectGlassSegment(GlassSegment::SqlPlan));
    assert_eq!(app.glass_segment(), GlassSegment::SqlPlan);

    app.dispatch(UiAction::ToggleGlassCard);
    assert!(!app.glass_visible());
    let out_no_glass = run_frame_with_events(&ctx, &mut app, Vec2::new(1024.0, 680.0), Vec::new());
    assert!(!out_no_glass.shapes.is_empty());

    app.dispatch(UiAction::ToggleGlassCard);
    assert!(app.glass_visible());
    let out_narrow = run_frame_with_events(&ctx, &mut app, Vec2::new(1024.0, 680.0), Vec::new());
    assert!(!out_narrow.shapes.is_empty());

    app.dispatch(UiAction::ToggleSidebarCollapsed);
    assert!(app.sidebar_collapsed());
    let out_collapsed = run_frame_with_events(&ctx, &mut app, Vec2::new(1024.0, 680.0), Vec::new());
    assert!(!out_collapsed.shapes.is_empty());

    app.dispatch(UiAction::ToggleSidebarCollapsed);
    assert!(!app.sidebar_collapsed());

    app.dispatch(UiAction::SelectDataset("accounts".to_owned()));
    assert_eq!(app.active_dataset(), Some("accounts"));
    assert_eq!(app.query_result().rows.len(), 8);

    app.dispatch(UiAction::ExportJson);
    let _ = run_frame_with_events(&ctx, &mut app, Vec2::new(1440.0, 900.0), Vec::new());
    let json = app.last_exported_json().unwrap();
    assert!(json.contains("ACC-1001"));
    assert!(app.status_message().is_some());
}

#[test]
fn live_toml_theme_reload_retains_on_error_and_cycles_density() {
    let temp = TempDirGuard::new("idbx_theme_live");
    let path = temp.file("live_theme.toml");
    let initial = ThemeConfig::default();
    ThemeLoader::save_to_path(&path, &initial).unwrap();

    let watcher = ThemeWatcher::new(&path, Duration::from_millis(5)).unwrap();
    let mut app = IdbxApp::new(watcher, Box::new(InMemoryDataSource::seeded_default())).unwrap();
    app.skip_startup();
    let ctx = Context::default();
    let size = Vec2::new(1440.0, 900.0);

    let _ = run_frame_with_events(&ctx, &mut app, size, Vec::new());
    assert_eq!(app.theme().name, "Obsidian & Slate Glass");
    let initial_row_h = app.theme().spacing.row_height;

    app.dispatch(UiAction::CycleDensity);
    assert_eq!(app.theme().spacing.density, DensityPreset::Spacious);
    assert!(app.theme().spacing.row_height > initial_row_h);

    std::thread::sleep(Duration::from_millis(20));
    fs::write(&path, "colors = [invalid").unwrap();
    bump_mtime(&path, 2);
    let _ = run_frame_with_events(&ctx, &mut app, size, Vec::new());
    assert!(app.theme_error().is_some());
    assert_eq!(app.theme().name, "Obsidian & Slate Glass");

    let mut updated = ThemeConfig {
        name: "Midnight Frost".to_owned(),
        ..Default::default()
    };
    updated.colors.accent = "#10B981".to_owned();
    updated.opacity.blur = 36.0;
    ThemeLoader::save_to_path(&path, &updated).unwrap();
    bump_mtime(&path, 4);
    std::thread::sleep(Duration::from_millis(20));
    let _ = run_frame_with_events(&ctx, &mut app, size, Vec::new());

    assert!(app.theme_error().is_none());
    assert_eq!(app.theme().name, "Midnight Frost");
    assert_eq!(
        app.theme().colors.accent,
        Color32::from_rgb(0x10, 0xB9, 0x81)
    );
    assert_eq!(app.theme().opacity.blur, 36.0);

    app.dispatch(UiAction::SwitchThemePreset(
        "themes/slate_glass.json".to_owned(),
    ));
    let _ = run_frame_with_events(&ctx, &mut app, size, Vec::new());
    assert_eq!(app.theme().name, "Slate Glass");
}

#[test]
fn inline_filter_bar_enter_and_invalid_font_path_are_handled_cleanly() {
    let ctx = Context::default();
    let mut app =
        IdbxApp::new_headless_with_source(Box::new(InMemoryDataSource::seeded_default())).unwrap();
    let size = Vec2::new(1440.0, 900.0);

    let _ = run_frame_with_events(&ctx, &mut app, size, Vec::new());
    ctx.memory_mut(|m| m.request_focus(IdbxApp::table_filter_id()));

    let _ = run_frame_with_events(
        &ctx,
        &mut app,
        size,
        vec![Event::Text("WHERE cleared = false".to_owned())],
    );
    let _ = run_frame_with_events(
        &ctx,
        &mut app,
        size,
        vec![
            key_press(Key::Enter, Modifiers::NONE),
            key_release(Key::Enter, Modifiers::NONE),
        ],
    );
    assert!(app.parse_error().is_none());
    assert_eq!(app.query_result().rows.len(), 3);

    let temp = TempDirGuard::new("idbx_bad_font");
    let font_theme_path = temp.file("bad_font_theme.toml");
    let mut cfg = ThemeConfig::default();
    cfg.fonts.ui_font_path = Some(temp.file("nonexistent_font.ttf").display().to_string());
    ThemeLoader::save_to_path(&font_theme_path, &cfg).unwrap();

    let watcher = ThemeWatcher::new(&font_theme_path, Duration::from_millis(5)).unwrap();
    let mut font_app =
        IdbxApp::new(watcher, Box::new(InMemoryDataSource::seeded_default())).unwrap();
    font_app.skip_startup();
    let out = run_frame_with_events(&ctx, &mut font_app, size, Vec::new());
    assert!(!out.shapes.is_empty());
    assert_eq!(font_app.query_result().rows.len(), 18);
    assert!(font_app.font_load_error().is_some());

    let out_second = run_frame_with_events(&ctx, &mut font_app, size, Vec::new());
    assert!(!out_second.shapes.is_empty());
    assert!(font_app.font_load_error().is_some());

    app.dispatch(UiAction::CycleDensity);
    assert_eq!(app.theme().spacing.density, DensityPreset::Spacious);
    let out_spacious_narrow =
        run_frame_with_events(&ctx, &mut app, Vec2::new(1024.0, 680.0), Vec::new());
    assert!(!out_spacious_narrow.shapes.is_empty());

    app.dispatch(UiAction::ClearFilter);
    assert_eq!(
        app.active_sidebar_item(),
        &ActiveSidebarItem::Dataset("transactions".to_owned())
    );

    app.dispatch(UiAction::SwitchThemePreset(
        "themes/slate_glass.json".to_owned(),
    ));
    let out_slate_narrow =
        run_frame_with_events(&ctx, &mut app, Vec2::new(1024.0, 680.0), Vec::new());
    assert!(!out_slate_narrow.shapes.is_empty());
}

fn bump_mtime(path: &Path, offset_secs: u64) {
    let target = SystemTime::now() + Duration::from_secs(offset_secs);
    let file = fs::OpenOptions::new().write(true).open(path).unwrap();
    file.set_modified(target).unwrap();
}

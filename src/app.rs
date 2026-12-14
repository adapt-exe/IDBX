use std::collections::{BTreeSet, HashSet};
use std::path::Path;
use std::time::Duration;

use eframe::App;
use egui::{
    Align, Frame, Id, Key, KeyboardShortcut, Layout, Margin, Modifiers, Rect, Ui, Vec2, pos2,
};

use crate::data::{
    CellValue, ColumnDef, DataSource, DatasetMeta, DatasetSummary, QueryParser, QueryPlan,
    QueryResult, SortDirection, SortSpec, SqliteDataSource, export_csv_to_path,
    export_json_to_path, import_csv_file, import_json_file,
};
use crate::error::IdbxError;
use crate::theme::{ResolvedTheme, ThemeConfig, ThemeWatcher};
use crate::ui::command_bar::{self, CommandBarProps};
use crate::ui::data_table::{self, ActiveCellEdit, AddColumnDraft, DataTableProps};
use crate::ui::glass_card::{self, GlassCardProps};
use crate::ui::rail;
use crate::ui::sidebar::{self, SidebarProps};
use crate::ui::startup::{self, StartupPhase, StartupState};
use crate::ui::table_builder::{self, NewTableDraft};
use crate::ui::theme_bridge::{
    apply_theme_to_context, invalidate_font_cache, paint_rounded_gradient_mesh,
};
use crate::ui::{ActiveSidebarItem, EditMove, GlassSegment, RailTab, SelectAllState, UiAction};

const SHORTCUT_CMD_K: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::K);
const SHORTCUT_CMD_N: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::N);
const MAX_RECENT_QUERIES: usize = 12;

pub struct IdbxApp {
    startup: StartupState,
    theme_watcher: ThemeWatcher,
    data_source: Box<dyn DataSource>,
    datasets: Vec<DatasetMeta>,
    active_dataset: Option<String>,
    query_input: String,
    active_plan: QueryPlan,
    query_result: QueryResult,
    summary: DatasetSummary,
    parse_error: Option<String>,
    operation_error: Option<String>,
    recent_queries: Vec<String>,
    active_sidebar_item: ActiveSidebarItem,
    sidebar_collapsed: bool,
    rail_tab: RailTab,
    glass_segment: GlassSegment,
    glass_visible: bool,
    selected_rows: BTreeSet<u64>,
    selected_cell: Option<(u64, usize)>,
    active_edit: Option<ActiveCellEdit>,
    add_column_draft: AddColumnDraft,
    table_builder_open: bool,
    table_builder_draft: NewTableDraft,
    status_message: Option<String>,
    status_is_error: bool,
    last_exported_json: Option<String>,
    pending_clipboard: Option<String>,
    pending_focus_command_bar: bool,
    pending_focus_table_builder: bool,
    pending_invalidate_font_cache: bool,
    font_load_error: Option<String>,
}

impl IdbxApp {
    pub fn new(
        theme_watcher: ThemeWatcher,
        data_source: Box<dyn DataSource>,
    ) -> Result<Self, IdbxError> {
        let datasets = data_source.list_datasets();
        let active_dataset = datasets.first().map(|d| d.id.clone());
        let active_plan = QueryPlan::default();

        let (query_result, summary) = if let Some(ds_id) = active_dataset.as_deref() {
            (
                data_source.query(ds_id, &active_plan)?,
                data_source.summary(ds_id)?,
            )
        } else {
            (QueryResult::empty(), DatasetSummary::empty())
        };

        let active_sidebar_item = if active_dataset.is_some() {
            ActiveSidebarItem::NewQuery
        } else {
            ActiveSidebarItem::NewTable
        };

        Ok(Self {
            startup: StartupState::new(),
            theme_watcher,
            data_source,
            datasets,
            active_dataset,
            query_input: String::new(),
            active_plan,
            query_result,
            summary,
            parse_error: None,
            operation_error: None,
            recent_queries: Vec::new(),
            active_sidebar_item,
            sidebar_collapsed: false,
            rail_tab: RailTab::TableGrid,
            glass_segment: GlassSegment::Overview,
            glass_visible: true,
            selected_rows: BTreeSet::new(),
            selected_cell: None,
            active_edit: None,
            add_column_draft: AddColumnDraft::default(),
            table_builder_open: false,
            table_builder_draft: NewTableDraft::new(),
            status_message: None,
            status_is_error: false,
            last_exported_json: None,
            pending_clipboard: None,
            pending_focus_command_bar: false,
            pending_focus_table_builder: false,
            pending_invalidate_font_cache: false,
            font_load_error: None,
        })
    }

    pub fn new_headless() -> Result<Self, IdbxError> {
        let watcher = ThemeWatcher::with_fallback(
            "theme.toml",
            Duration::from_millis(250),
            ThemeConfig::default(),
        )?;
        let sqlite = SqliteDataSource::open_in_memory()?;
        Self::new(watcher, Box::new(sqlite))
    }

    pub fn new_headless_with_source(data_source: Box<dyn DataSource>) -> Result<Self, IdbxError> {
        let watcher = ThemeWatcher::with_fallback(
            "theme.toml",
            Duration::from_millis(250),
            ThemeConfig::default(),
        )?;
        let mut app = Self::new(watcher, data_source)?;
        app.startup = StartupState::ready();
        Ok(app)
    }

    pub fn command_bar_id() -> Id {
        Id::unique("idbx_command_bar_input")
    }

    pub fn table_filter_id() -> Id {
        Id::unique("idbx_table_filter_input")
    }

    pub fn cell_edit_id() -> Id {
        Id::unique("idbx_cell_edit_input")
    }

    pub fn add_column_input_id() -> Id {
        Id::unique("idbx_add_col_input")
    }

    pub fn startup_phase(&self) -> StartupPhase {
        self.startup.phase()
    }

    pub fn startup_state(&self) -> &StartupState {
        &self.startup
    }

    pub fn startup_state_mut(&mut self) -> &mut StartupState {
        &mut self.startup
    }

    pub fn skip_startup(&mut self) {
        self.startup.skip_to_ready();
    }

    pub fn theme(&self) -> &ResolvedTheme {
        self.theme_watcher.current()
    }

    pub fn theme_error(&self) -> Option<&IdbxError> {
        self.theme_watcher.last_error()
    }

    pub fn datasets(&self) -> &[DatasetMeta] {
        &self.datasets
    }

    pub fn active_dataset(&self) -> Option<&str> {
        self.active_dataset.as_deref()
    }

    pub fn query_input(&self) -> &str {
        &self.query_input
    }

    pub fn set_query_input(&mut self, value: impl Into<String>) {
        self.query_input = value.into();
    }

    pub fn query_result(&self) -> &QueryResult {
        &self.query_result
    }

    pub fn summary(&self) -> &DatasetSummary {
        &self.summary
    }

    pub fn active_plan(&self) -> &QueryPlan {
        &self.active_plan
    }

    pub fn parse_error(&self) -> Option<&str> {
        self.parse_error.as_deref()
    }

    pub fn recent_queries(&self) -> &[String] {
        &self.recent_queries
    }

    pub fn selected_rows(&self) -> &BTreeSet<u64> {
        &self.selected_rows
    }

    pub fn selected_cell(&self) -> Option<(u64, usize)> {
        self.selected_cell
    }

    pub fn active_edit(&self) -> Option<&ActiveCellEdit> {
        self.active_edit.as_ref()
    }

    pub fn active_edit_mut(&mut self) -> Option<&mut ActiveCellEdit> {
        self.active_edit.as_mut()
    }

    pub fn add_column_draft(&self) -> &AddColumnDraft {
        &self.add_column_draft
    }

    pub fn add_column_draft_mut(&mut self) -> &mut AddColumnDraft {
        &mut self.add_column_draft
    }

    pub fn is_table_builder_open(&self) -> bool {
        self.table_builder_open
    }

    pub fn table_builder_draft(&self) -> &NewTableDraft {
        &self.table_builder_draft
    }

    pub fn table_builder_draft_mut(&mut self) -> &mut NewTableDraft {
        &mut self.table_builder_draft
    }

    pub fn select_all_state(&self) -> SelectAllState {
        let selected_visible = self
            .query_result
            .rows
            .iter()
            .filter(|r| self.selected_rows.contains(&r.id))
            .count();
        SelectAllState::from_counts(selected_visible, self.query_result.rows.len())
    }

    pub fn rail_tab(&self) -> RailTab {
        self.rail_tab
    }

    pub fn glass_segment(&self) -> GlassSegment {
        self.glass_segment
    }

    pub fn glass_visible(&self) -> bool {
        self.glass_visible
    }

    pub fn sidebar_collapsed(&self) -> bool {
        self.sidebar_collapsed
    }

    pub fn active_sidebar_item(&self) -> &ActiveSidebarItem {
        &self.active_sidebar_item
    }

    pub fn status_message(&self) -> Option<&str> {
        self.status_message.as_deref()
    }

    pub fn last_exported_json(&self) -> Option<&str> {
        self.last_exported_json.as_deref()
    }

    pub fn font_load_error(&self) -> Option<&str> {
        self.font_load_error.as_deref()
    }

    pub fn operation_error(&self) -> Option<&str> {
        self.operation_error.as_deref()
    }

    pub fn poll_theme(&mut self) -> bool {
        self.theme_watcher.poll()
    }

    pub fn import_data_from_path(&mut self, path: &Path) -> Result<String, IdbxError> {
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .map(str::to_ascii_lowercase);
        let imported = match ext.as_deref() {
            Some("csv") => import_csv_file(path, &self.datasets)?,
            Some("json") => import_json_file(path, &self.datasets)?,
            Some(other) => {
                return Err(IdbxError::ImportError(format!(
                    "unsupported file extension '.{other}' (expected .csv or .json)"
                )));
            }
            None => {
                return Err(IdbxError::ImportError(
                    "import file must have a .csv or .json extension".to_owned(),
                ));
            }
        };

        let table_id = imported.meta.id.clone();
        let row_count = imported.rows.len();
        self.data_source
            .replace_or_import_table(imported.meta, imported.schema, imported.rows)?;
        self.datasets = self.data_source.list_datasets();
        self.select_dataset_checked(&table_id)?;
        self.status_message = Some(format!("Imported '{table_id}' ({row_count} rows)"));
        self.status_is_error = false;
        Ok(table_id)
    }

    pub fn open_sqlite_from_path(&mut self, path: &Path) -> Result<(), IdbxError> {
        let sqlite = SqliteDataSource::open_external(path)?;
        let datasets = sqlite.list_datasets();
        let first_ds = datasets.first().map(|d| d.id.clone());
        let (query_result, summary) = if let Some(ds_id) = first_ds.as_deref() {
            (
                sqlite.query(ds_id, &QueryPlan::default())?,
                sqlite.summary(ds_id)?,
            )
        } else {
            (QueryResult::empty(), DatasetSummary::empty())
        };

        self.data_source = Box::new(sqlite);
        self.datasets = datasets;
        self.active_dataset = first_ds.clone();
        self.active_plan = QueryPlan::default();
        self.query_result = query_result;
        self.summary = summary;
        self.query_input.clear();
        self.parse_error = None;
        self.operation_error = None;
        self.recent_queries.clear();
        self.selected_rows.clear();
        self.selected_cell = None;
        self.active_edit = None;
        self.add_column_draft = AddColumnDraft::default();
        self.active_sidebar_item = match first_ds {
            Some(id) => ActiveSidebarItem::Dataset(id),
            None => ActiveSidebarItem::NewTable,
        };
        let label = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("SQLite database");
        self.status_message = Some(format!("Opened {label} ({} tables)", self.datasets.len()));
        self.status_is_error = false;
        Ok(())
    }

    pub fn export_csv_to_path(&mut self, path: &Path) -> Result<usize, IdbxError> {
        if self.active_dataset.is_none() {
            return Err(IdbxError::UnknownDataset("none".to_owned()));
        }
        let count = export_csv_to_path(&self.query_result, &self.selected_rows, path)?;
        self.status_message = Some(format!("Exported {count} rows to CSV"));
        self.status_is_error = false;
        Ok(count)
    }

    pub fn export_json_to_path(&mut self, path: &Path) -> Result<usize, IdbxError> {
        if self.active_dataset.is_none() {
            return Err(IdbxError::UnknownDataset("none".to_owned()));
        }
        let count = export_json_to_path(&self.query_result, &self.selected_rows, path)?;
        self.status_message = Some(format!("Exported {count} rows to JSON"));
        self.status_is_error = false;
        Ok(count)
    }

    pub fn render(&mut self, ui: &mut Ui) {
        if self.theme_watcher.poll() || self.pending_invalidate_font_cache {
            invalidate_font_cache(ui.ctx());
            self.pending_invalidate_font_cache = false;
        }

        let theme = self.theme_watcher.current().clone();
        match apply_theme_to_context(ui.ctx(), &theme) {
            Ok(()) => self.font_load_error = None,
            Err(err) => self.font_load_error = Some(err.to_string()),
        }

        if let Some(json) = self.pending_clipboard.take() {
            ui.ctx().copy_text(json);
        }

        if !self.startup.is_ready() {
            startup::show(ui, &mut self.startup, &theme);
            if !self.startup.is_ready() || self.startup.take_painted_before_ready() {
                return;
            }
        }

        ui.ctx().request_repaint_after(Duration::from_millis(250));

        if let Some(edit) = &self.active_edit
            && edit.error.is_some()
        {
            let err_widget_id = Self::cell_edit_id().with((edit.row_id, edit.col_idx));
            ui.ctx().memory_mut(|m| m.request_focus(err_widget_id));
        }

        let focused_before = ui.ctx().memory(|m| m.focused());

        if !self.table_builder_open {
            if ui.ctx().input_mut(|i| i.consume_shortcut(&SHORTCUT_CMD_K)) {
                self.dispatch(UiAction::FocusCommandBar);
            }
            if ui.ctx().input_mut(|i| i.consume_shortcut(&SHORTCUT_CMD_N)) {
                self.dispatch(UiAction::OpenNewTableBuilder);
            }
        }

        if !self.table_builder_open {
            let any_widget_focused = ui.ctx().memory(|m| m.focused().is_some());
            if !any_widget_focused
                && self.active_edit.is_none()
                && let Some((row_id, col_idx)) = self.selected_cell
                && ui.ctx().input_mut(|i| {
                    i.consume_key(Modifiers::NONE, Key::Enter)
                        || i.consume_key(Modifiers::NONE, Key::F2)
                })
            {
                self.dispatch(UiAction::BeginCellEdit { row_id, col_idx });
            }
        } else {
            let active_cell_widget_id = self
                .active_edit
                .as_ref()
                .map(|e| Self::cell_edit_id().with((e.row_id, e.col_idx)));
            ui.ctx().memory_mut(|m| {
                for bg_id in [
                    Some(Self::command_bar_id()),
                    Some(Self::table_filter_id()),
                    Some(Self::add_column_input_id()),
                    Some(Self::cell_edit_id()),
                    active_cell_widget_id,
                ]
                .into_iter()
                .flatten()
                {
                    if m.has_focus(bg_id) {
                        m.surrender_focus(bg_id);
                    }
                }
            });
        }

        if self.pending_focus_command_bar {
            ui.ctx()
                .memory_mut(|m| m.request_focus(Self::command_bar_id()));
            self.pending_focus_command_bar = false;
        }

        let c = &theme.colors;
        paint_rounded_gradient_mesh(
            ui.painter(),
            ui.max_rect(),
            0.0,
            c.workspace_gradient_top,
            c.workspace_bg,
            c.workspace_gradient_bottom,
        );

        let mut collected_actions = Vec::new();

        if !self.sidebar_collapsed {
            egui::Panel::left("idbx_sidebar")
                .resizable(false)
                .exact_size(theme.spacing.sidebar_width)
                .frame(Frame::NONE)
                .show_separator_line(false)
                .show(ui, |ui| {
                    let actions = sidebar::show(
                        ui,
                        SidebarProps {
                            datasets: &self.datasets,
                            active_dataset: self.active_dataset.as_deref(),
                            recent_queries: &self.recent_queries,
                            active_item: &self.active_sidebar_item,
                            theme: &theme,
                        },
                    );
                    collected_actions.extend(actions);
                });
        }

        collected_actions.extend(self.render_central_workspace(ui, &theme));

        if self.table_builder_open {
            if self.pending_focus_table_builder {
                ui.ctx()
                    .memory_mut(|m| m.request_focus(table_builder::table_name_id()));
                self.pending_focus_table_builder = false;
            }
            collected_actions.extend(table_builder::show(
                ui.ctx(),
                &mut self.table_builder_draft,
                &theme,
            ));
        }

        collected_actions.sort_by_key(|action| match action {
            UiAction::CancelCellEdit | UiAction::CommitCellEdit { .. } => 0u8,
            _ => 1u8,
        });
        let executed_query = collected_actions
            .iter()
            .any(|a| matches!(a, UiAction::ExecuteQuery(_)));
        for action in collected_actions {
            self.dispatch(action);
        }

        if executed_query
            && self.parse_error.is_some()
            && let Some(bar_id) = focused_before
            && (bar_id == Self::command_bar_id() || bar_id == Self::table_filter_id())
        {
            ui.ctx().memory_mut(|m| m.request_focus(bar_id));
        }

        if self.pending_focus_command_bar {
            ui.ctx()
                .memory_mut(|m| m.request_focus(Self::command_bar_id()));
            self.pending_focus_command_bar = false;
        }
    }

    fn render_central_workspace(&mut self, ui: &mut Ui, theme: &ResolvedTheme) -> Vec<UiAction> {
        let mut collected_actions = Vec::new();
        let pad = theme.spacing.panel_padding.round().clamp(0.0, 127.0) as i8;

        egui::CentralPanel::no_frame()
            .frame(Frame::NONE.inner_margin(Margin::same(pad)))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(theme.spacing.item_spacing);

                let bg_interactive = !self.has_cell_edit_error() && !self.table_builder_open;
                collected_actions.extend(command_bar::show(
                    ui,
                    CommandBarProps {
                        command_bar_id: Self::command_bar_id(),
                        query_input: &mut self.query_input,
                        active_dataset: self.active_dataset.as_deref(),
                        sidebar_collapsed: self.sidebar_collapsed,
                        glass_visible: self.glass_visible,
                        interactive: bg_interactive,
                        theme,
                    },
                ));

                let body_rect = ui.available_rect_before_wrap();
                let mut body_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt("idbx_body")
                        .max_rect(body_rect)
                        .layout(Layout::left_to_right(Align::Min)),
                );
                let gap = theme.spacing.item_spacing.max(10.0);
                body_ui.spacing_mut().item_spacing.x = gap;

                collected_actions.extend(rail::show(&mut body_ui, self.rail_tab, theme));

                let after_rail = body_ui.available_rect_before_wrap();
                let body_h = after_rail.height().max(120.0);
                let avail_w = after_rail.width().max(40.0);

                if self.glass_visible {
                    let usable_w = (avail_w - gap).max(20.0);
                    let (table_w, glass_w) = if usable_w >= 400.0 {
                        let max_glass = (usable_w - 220.0).max(210.0);
                        let gw = (avail_w * 0.34).clamp(268.0, 340.0).min(max_glass);
                        let tw = (usable_w - gw).max(180.0);
                        (tw, gw)
                    } else {
                        let gw = (usable_w * 0.44).clamp(10.0, usable_w - 10.0);
                        let tw = (usable_w - gw).max(10.0);
                        (tw, gw)
                    };

                    let table_rect =
                        Rect::from_min_size(after_rail.min, Vec2::new(table_w, body_h));
                    collected_actions.extend(self.render_data_table_pane(
                        &mut body_ui,
                        table_rect,
                        theme,
                    ));

                    let glass_rect = Rect::from_min_size(
                        pos2(table_rect.right() + gap, after_rail.top()),
                        Vec2::new(glass_w, body_h),
                    );
                    collected_actions.extend(self.render_glass_pane(&mut body_ui, glass_rect, theme));
                } else {
                    let table_rect = Rect::from_min_size(
                        after_rail.min,
                        Vec2::new(avail_w, body_h),
                    );
                    collected_actions.extend(self.render_data_table_pane(
                        &mut body_ui,
                        table_rect,
                        theme,
                    ));
                }
            });

        collected_actions
    }

    fn render_data_table_pane(
        &mut self,
        body_ui: &mut Ui,
        rect: Rect,
        theme: &ResolvedTheme,
    ) -> Vec<UiAction> {
        let mut table_ui = body_ui.new_child(
            egui::UiBuilder::new()
                .id_salt("idbx_table_pane")
                .max_rect(rect)
                .layout(Layout::top_down(Align::Min)),
        );
        let input_locked = self.has_cell_edit_error() || self.table_builder_open;
        data_table::show(
            &mut table_ui,
            DataTableProps {
                table_filter_id: Self::table_filter_id(),
                cell_edit_id: Self::cell_edit_id(),
                add_column_input_id: Self::add_column_input_id(),
                has_active_dataset: self.active_dataset.is_some(),
                query_input: &mut self.query_input,
                result: &self.query_result,
                active_sort: self.active_plan.sort.as_ref(),
                selected_rows: &self.selected_rows,
                selected_cell: self.selected_cell,
                active_edit: &mut self.active_edit,
                add_column_draft: &mut self.add_column_draft,
                parse_error: self.parse_error.as_deref(),
                operation_error: self.operation_error.as_deref(),
                input_locked,
                theme,
            },
        )
    }

    fn render_glass_pane(
        &self,
        body_ui: &mut Ui,
        rect: Rect,
        theme: &ResolvedTheme,
    ) -> Vec<UiAction> {
        let mut glass_ui = body_ui.new_child(
            egui::UiBuilder::new()
                .id_salt("idbx_glass_pane")
                .max_rect(rect)
                .layout(Layout::top_down(Align::Min)),
        );
        let theme_path_str = self.theme_watcher.path().display().to_string();
        let theme_err_str = self
            .theme_watcher
            .last_error()
            .map(ToString::to_string)
            .or_else(|| self.font_load_error.clone());
        let desc = self.active_dataset_description();
        glass_card::show(
            &mut glass_ui,
            GlassCardProps {
                segment: self.glass_segment,
                summary: &self.summary,
                dataset_description: desc,
                result: &self.query_result,
                plan: &self.active_plan,
                selected_count: self.selected_rows.len(),
                parse_error: self.parse_error.as_deref(),
                theme_path: &theme_path_str,
                theme_error: theme_err_str.as_deref(),
                status_message: self.status_message.as_deref(),
                status_is_error: self.status_is_error,
                theme,
            },
        )
    }

    pub fn dispatch(&mut self, action: UiAction) {
        match action {
            UiAction::NewQuery => {
                if !self.has_cell_edit_error() {
                    self.reset_to_new_query();
                }
            }
            UiAction::FocusCommandBar => {
                if self.active_edit.is_some() && !self.has_cell_edit_error() {
                    self.commit_cell_edit(EditMove::Stay);
                }
                if !self.has_cell_edit_error() {
                    self.pending_focus_command_bar = true;
                }
            }
            UiAction::ExecuteQuery(raw) => {
                if !self.has_cell_edit_error() {
                    self.execute_query(&raw, true);
                }
            }
            UiAction::SelectDataset(dataset_id) => {
                if !self.has_cell_edit_error() {
                    self.select_dataset(&dataset_id);
                }
            }
            UiAction::SelectRecentQuery(idx) => {
                if !self.has_cell_edit_error()
                    && let Some(query) = self.recent_queries.get(idx).cloned()
                {
                    self.execute_query(&query, false);
                    if self.parse_error.is_none() {
                        self.active_sidebar_item = ActiveSidebarItem::RecentQuery(idx);
                    }
                }
            }
            UiAction::ClearFilter => {
                if !self.has_cell_edit_error() {
                    self.query_input.clear();
                    self.active_plan = QueryPlan::default();
                    self.parse_error = None;
                    self.operation_error = None;
                    self.status_message = None;
                    self.status_is_error = false;
                    self.active_edit = None;
                    if let Some(ds) = self.active_dataset.clone() {
                        self.active_sidebar_item = ActiveSidebarItem::Dataset(ds);
                    }
                    self.refresh_active_plan();
                    self.sync_selection_with_result(false);
                }
            }
            UiAction::ToggleSidebarCollapsed => {
                self.sidebar_collapsed = !self.sidebar_collapsed;
            }
            UiAction::SelectRailTab(tab) => {
                self.rail_tab = tab;
                match tab {
                    RailTab::TableGrid => {}
                    RailTab::SqlConsole => {
                        self.glass_visible = true;
                        self.glass_segment = GlassSegment::SqlPlan;
                        if !self.has_cell_edit_error() {
                            self.pending_focus_command_bar = true;
                        }
                    }
                    RailTab::AnalyticsGlass => {
                        self.glass_visible = true;
                        self.glass_segment = GlassSegment::Overview;
                    }
                    RailTab::ThemeStudio => {
                        self.glass_visible = true;
                        self.glass_segment = GlassSegment::ThemeTokens;
                    }
                }
            }
            UiAction::SelectGlassSegment(segment) => {
                self.glass_segment = segment;
                self.glass_visible = true;
            }
            UiAction::ToggleGlassCard => {
                self.glass_visible = !self.glass_visible;
            }
            UiAction::ToggleSortColumn(col) => {
                if !self.has_cell_edit_error() {
                    self.toggle_sort_column(col);
                }
            }
            UiAction::ToggleRowSelection(row_id) => {
                if !self.has_cell_edit_error() && !self.selected_rows.remove(&row_id) {
                    self.selected_rows.insert(row_id);
                }
            }
            UiAction::ToggleSelectAllVisible => {
                if !self.has_cell_edit_error() {
                    self.toggle_select_all_visible();
                }
            }
            UiAction::CycleDensity => {
                let next = self.theme_watcher.current().spacing.density.next();
                if self.theme_watcher.set_density_override(Some(next)).is_ok() {
                    self.status_message = Some(format!("Density: {}", next.label()));
                    self.status_is_error = false;
                }
            }
            UiAction::ReloadTheme => {
                self.pending_invalidate_font_cache = true;
                self.handle_reload_theme();
            }
            UiAction::SwitchThemePreset(path) => {
                self.pending_invalidate_font_cache = true;
                self.handle_switch_preset(path);
            }
            UiAction::ExportJson => {
                if !self.has_cell_edit_error() {
                    self.export_json();
                }
            }
            UiAction::OpenNewTableBuilder => {
                if self.active_edit.is_some() && !self.has_cell_edit_error() {
                    self.commit_cell_edit(EditMove::Stay);
                }
                if self.active_edit.is_none() {
                    self.table_builder_open = true;
                    self.table_builder_draft = NewTableDraft::new();
                    self.active_sidebar_item = ActiveSidebarItem::NewTable;
                    self.pending_focus_table_builder = true;
                }
            }
            UiAction::CloseNewTableBuilder => {
                self.table_builder_open = false;
                self.pending_focus_table_builder = false;
                self.restore_sidebar_item_after_modal();
            }
            UiAction::CreateTableFromDraft => {
                self.create_table_from_draft();
            }
            UiAction::PromptImportData => {
                if !self.has_cell_edit_error() {
                    self.prompt_import_data();
                }
            }
            UiAction::PromptOpenSqlite => {
                if !self.has_cell_edit_error() {
                    self.prompt_open_sqlite();
                }
            }
            UiAction::PromptExportCsv => {
                if !self.has_cell_edit_error() {
                    self.prompt_export_csv();
                }
            }
            UiAction::PromptExportJson => {
                if !self.has_cell_edit_error() {
                    self.prompt_export_json();
                }
            }
            UiAction::AddDefaultRow => {
                if !self.has_cell_edit_error() {
                    self.add_default_row();
                }
            }
            UiAction::ToggleAddColumnStrip => {
                if !self.has_cell_edit_error() {
                    self.add_column_draft.open = !self.add_column_draft.open;
                    if !self.add_column_draft.open {
                        self.add_column_draft.name.clear();
                    }
                    self.add_column_draft.error = None;
                }
            }
            UiAction::SubmitNewColumn {
                name,
                kind,
                nullable,
            } => {
                if !self.has_cell_edit_error() {
                    self.submit_new_column(&name, kind, nullable);
                }
            }
            UiAction::DeleteSelectedRows => {
                if !self.has_cell_edit_error() {
                    self.delete_selected_rows();
                }
            }
            UiAction::SelectCell { row_id, col_idx } => {
                if !self.has_cell_edit_error() {
                    self.selected_cell = Some((row_id, col_idx));
                }
            }
            UiAction::BeginCellEdit { row_id, col_idx } => {
                self.begin_cell_edit(row_id, col_idx);
            }
            UiAction::CommitCellEdit { movement } => {
                self.commit_cell_edit(movement);
            }
            UiAction::CancelCellEdit => {
                self.active_edit = None;
            }
        }
    }

    fn has_cell_edit_error(&self) -> bool {
        self.active_edit
            .as_ref()
            .is_some_and(|edit| edit.error.is_some())
    }

    fn restore_sidebar_item_after_modal(&mut self) {
        self.active_sidebar_item = match &self.active_dataset {
            Some(ds) => ActiveSidebarItem::Dataset(ds.clone()),
            None => ActiveSidebarItem::NewTable,
        };
    }

    fn create_table_from_draft(&mut self) {
        let (name, description, columns) = match self.table_builder_draft.build_validated() {
            Ok(built) => built,
            Err(err) => {
                self.table_builder_draft.error = Some(err.to_string());
                return;
            }
        };

        if let Err(err) = self.data_source.create_table(&name, &description, &columns) {
            self.table_builder_draft.error = Some(err.to_string());
            return;
        }

        self.table_builder_open = false;
        self.pending_focus_table_builder = false;
        self.table_builder_draft.error = None;
        self.datasets = self.data_source.list_datasets();
        self.select_dataset(&name);
        self.status_message = Some(format!("Created table '{name}'"));
        self.status_is_error = false;
    }

    fn prompt_import_data(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Import CSV or JSON")
            .add_filter("Data Files", &["csv", "json"])
            .add_filter("CSV", &["csv"])
            .add_filter("JSON", &["json"])
            .pick_file()
            && let Err(err) = self.import_data_from_path(&path)
        {
            self.operation_error = Some(err.to_string());
            self.status_message = Some(format!("Import failed: {err}"));
            self.status_is_error = true;
        }
    }

    fn prompt_open_sqlite(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Open SQLite Database")
            .add_filter("SQLite Database", &["db", "sqlite", "sqlite3"])
            .pick_file()
            && let Err(err) = self.open_sqlite_from_path(&path)
        {
            self.operation_error = Some(err.to_string());
            self.status_message = Some(format!("Open SQLite failed: {err}"));
            self.status_is_error = true;
        }
    }

    fn prompt_export_csv(&mut self) {
        let Some(ds_name) = self.active_dataset.clone() else {
            self.status_message = Some("No active table to export".to_owned());
            self.status_is_error = true;
            return;
        };
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Export CSV")
            .set_file_name(format!("{ds_name}.csv"))
            .add_filter("CSV", &["csv"])
            .save_file()
            && let Err(err) = self.export_csv_to_path(&path)
        {
            self.status_message = Some(format!("CSV export failed: {err}"));
            self.status_is_error = true;
        }
    }

    fn prompt_export_json(&mut self) {
        let Some(ds_name) = self.active_dataset.clone() else {
            self.status_message = Some("No active table to export".to_owned());
            self.status_is_error = true;
            return;
        };
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Export JSON")
            .set_file_name(format!("{ds_name}.json"))
            .add_filter("JSON", &["json"])
            .save_file()
            && let Err(err) = self.export_json_to_path(&path)
        {
            self.status_message = Some(format!("JSON export failed: {err}"));
            self.status_is_error = true;
        }
    }

    fn add_default_row(&mut self) {
        let Some(ds_name) = self.active_dataset.clone() else {
            return;
        };
        match self.data_source.insert_row(&ds_name, &[]) {
            Ok(row_id) => {
                self.operation_error = None;
                self.datasets = self.data_source.list_datasets();
                self.refresh_active_plan();
                self.sync_selection_with_result(false);
                if !self.query_result.columns.is_empty()
                    && self.query_result.rows.iter().any(|r| r.id == row_id)
                {
                    self.selected_cell = Some((row_id, 0));
                }
                self.status_message = Some(format!("Added row #{}", row_id as i64));
                self.status_is_error = false;
            }
            Err(err) => {
                self.operation_error = Some(err.to_string());
                self.status_message = Some(format!("Add row failed: {err}"));
                self.status_is_error = true;
            }
        }
    }

    fn submit_new_column(&mut self, name: &str, kind: crate::data::ColumnKind, nullable: bool) {
        let Some(ds_name) = self.active_dataset.clone() else {
            return;
        };
        let trimmed = name.trim();
        let col = ColumnDef::new(trimmed, kind).with_nullable(nullable);
        match self.data_source.add_column(&ds_name, &col) {
            Ok(()) => {
                self.add_column_draft = AddColumnDraft::default();
                self.operation_error = None;
                self.datasets = self.data_source.list_datasets();
                self.refresh_active_plan();
                self.sync_selection_with_result(false);
                self.status_message = Some(format!("Added column '{}'", col.name));
                self.status_is_error = false;
            }
            Err(err) => {
                self.add_column_draft.error = Some(err.to_string());
                self.add_column_draft.request_focus = true;
            }
        }
    }

    fn delete_selected_rows(&mut self) {
        let Some(ds_name) = self.active_dataset.clone() else {
            return;
        };
        if self.selected_rows.is_empty() {
            return;
        }
        let ids: Vec<u64> = self.selected_rows.iter().copied().collect();
        match self.data_source.delete_rows(&ds_name, &ids) {
            Ok(deleted) => {
                self.operation_error = None;
                self.selected_rows.clear();
                self.selected_cell = None;
                self.active_edit = None;
                self.datasets = self.data_source.list_datasets();
                self.refresh_active_plan();
                self.status_message = Some(format!("Deleted {deleted} rows"));
                self.status_is_error = false;
            }
            Err(err) => {
                self.operation_error = Some(err.to_string());
                self.status_message = Some(format!("Delete failed: {err}"));
                self.status_is_error = true;
            }
        }
    }

    fn begin_cell_edit(&mut self, row_id: u64, col_idx: usize) {
        if self.has_cell_edit_error() {
            return;
        }
        if let Some(existing) = &self.active_edit {
            if existing.row_id == row_id && existing.col_idx == col_idx {
                return;
            }
            self.commit_cell_edit(EditMove::Stay);
            if self.active_edit.is_some() {
                return;
            }
        }
        let Some(row) = self.query_result.rows.iter().find(|r| r.id == row_id) else {
            return;
        };
        let Some(cell) = row.cells.get(col_idx) else {
            return;
        };
        if col_idx >= self.query_result.columns.len() {
            return;
        }
        self.selected_cell = Some((row_id, col_idx));
        self.active_edit = Some(ActiveCellEdit {
            row_id,
            col_idx,
            buffer: cell.format_edit_string(),
            error: None,
            request_focus: true,
        });
    }

    fn commit_cell_edit(&mut self, movement: EditMove) {
        let Some(mut edit) = self.active_edit.take() else {
            return;
        };
        let Some(ds_name) = self.active_dataset.clone() else {
            return;
        };
        let Some(row_pos) = self
            .query_result
            .rows
            .iter()
            .position(|r| r.id == edit.row_id)
        else {
            return;
        };
        let Some(col) = self.query_result.columns.get(edit.col_idx).cloned() else {
            return;
        };

        let parsed = match CellValue::parse_for_column(&col, &edit.buffer) {
            Ok(val) => val,
            Err(err) => {
                edit.error = Some(err.to_string());
                edit.request_focus = true;
                self.active_edit = Some(edit);
                return;
            }
        };

        let old_ids: HashSet<u64> = self.query_result.rows.iter().map(|r| r.id).collect();
        let parsed_for_pk = match &parsed {
            CellValue::Integer(v) if col.name.eq_ignore_ascii_case("id") => Some(*v as u64),
            _ => None,
        };

        if let Err(err) = self
            .data_source
            .update_cell(&ds_name, edit.row_id, &col.name, parsed)
        {
            edit.error = Some(err.to_string());
            edit.request_focus = true;
            self.active_edit = Some(edit);
            return;
        }

        self.operation_error = None;
        self.datasets = self.data_source.list_datasets();
        self.refresh_active_plan();
        self.status_message = Some(format!("Updated '{}'", col.name));
        self.status_is_error = false;

        let mut effective_row_id = edit.row_id;
        if !self.query_result.rows.iter().any(|r| r.id == edit.row_id)
            && let Some(new_id) = parsed_for_pk
            && !old_ids.contains(&new_id)
            && self.query_result.rows.iter().any(|r| r.id == new_id)
        {
            effective_row_id = new_id;
            if self.selected_rows.remove(&edit.row_id) {
                self.selected_rows.insert(new_id);
            }
        }
        self.sync_selection_with_result(true);

        let rows = &self.query_result.rows;
        let col_count = self.query_result.columns.len();
        if rows.is_empty() || col_count == 0 {
            self.selected_cell = None;
            return;
        }

        let current_row_pos = rows
            .iter()
            .position(|r| r.id == effective_row_id)
            .unwrap_or_else(|| row_pos.min(rows.len() - 1));

        match movement {
            EditMove::Stay => {
                let stay_row = rows
                    .iter()
                    .find(|r| r.id == effective_row_id)
                    .map_or(rows[current_row_pos].id, |r| r.id);
                self.selected_cell = Some((stay_row, edit.col_idx));
            }
            EditMove::NextRow => {
                let target_row = if current_row_pos + 1 < rows.len() {
                    rows[current_row_pos + 1].id
                } else {
                    rows[current_row_pos].id
                };
                self.selected_cell = Some((target_row, edit.col_idx));
            }
            EditMove::NextCol => {
                if edit.col_idx + 1 < col_count {
                    self.begin_cell_edit(rows[current_row_pos].id, edit.col_idx + 1);
                } else if current_row_pos + 1 < rows.len() {
                    self.begin_cell_edit(rows[current_row_pos + 1].id, 0);
                } else {
                    self.selected_cell = Some((rows[current_row_pos].id, edit.col_idx));
                }
            }
            EditMove::PrevCol => {
                if edit.col_idx > 0 {
                    self.begin_cell_edit(rows[current_row_pos].id, edit.col_idx - 1);
                } else if current_row_pos > 0 {
                    self.begin_cell_edit(rows[current_row_pos - 1].id, col_count - 1);
                } else {
                    self.selected_cell = Some((rows[current_row_pos].id, edit.col_idx));
                }
            }
        }
    }

    fn handle_reload_theme(&mut self) {
        let reloaded = self.theme_watcher.force_reload();
        if let Some(err) = self.theme_watcher.last_error() {
            self.status_message = Some(format!("Theme reload error: {err}"));
            self.status_is_error = true;
        } else if reloaded {
            self.status_message = Some(format!("Reloaded '{}'", self.theme_watcher.current().name));
            self.status_is_error = false;
        } else {
            self.status_message = Some(format!(
                "Theme '{}' active",
                self.theme_watcher.current().name
            ));
            self.status_is_error = false;
        }
    }

    fn handle_switch_preset(&mut self, path: String) {
        match self.theme_watcher.switch_path(path) {
            Ok(()) => {
                self.status_message =
                    Some(format!("Loaded '{}'", self.theme_watcher.current().name));
                self.status_is_error = false;
            }
            Err(err) => {
                self.status_message = Some(format!("Preset load error: {err}"));
                self.status_is_error = true;
            }
        }
    }

    fn reset_to_new_query(&mut self) {
        self.query_input.clear();
        self.active_plan = QueryPlan::default();
        self.parse_error = None;
        self.operation_error = None;
        self.status_message = None;
        self.status_is_error = false;
        self.selected_rows.clear();
        self.active_edit = None;
        self.active_sidebar_item = ActiveSidebarItem::NewQuery;
        self.pending_focus_command_bar = true;
        self.refresh_active_plan();
        self.sync_selection_with_result(true);
    }

    fn select_dataset(&mut self, dataset_id: &str) {
        if let Err(err) = self.select_dataset_checked(dataset_id) {
            self.operation_error = Some(err.to_string());
            self.status_message = Some(format!("Failed to open '{dataset_id}': {err}"));
            self.status_is_error = true;
        }
    }

    fn select_dataset_checked(&mut self, dataset_id: &str) -> Result<(), IdbxError> {
        let plan = QueryPlan::default();
        let result = self.data_source.query(dataset_id, &plan)?;
        let summary = self.data_source.summary(dataset_id)?;
        let canonical = result.dataset.clone();
        self.active_dataset = Some(canonical.clone());
        self.active_plan = plan;
        self.query_result = result;
        self.summary = summary;
        self.query_input.clear();
        self.parse_error = None;
        self.operation_error = None;
        self.status_message = None;
        self.status_is_error = false;
        self.selected_rows.clear();
        self.selected_cell = None;
        self.active_edit = None;
        self.add_column_draft = AddColumnDraft::default();
        self.active_sidebar_item = ActiveSidebarItem::Dataset(canonical);
        Ok(())
    }

    fn execute_query(&mut self, raw: &str, record_recent: bool) {
        self.query_input = raw.to_owned();
        let trimmed = raw.trim();

        let plan = match QueryParser::parse(raw) {
            Ok(plan) => plan,
            Err(err) => {
                self.parse_error = Some(err.to_string());
                return;
            }
        };

        let target_dataset = match plan.dataset.as_deref().or(self.active_dataset.as_deref()) {
            Some(ds) => ds.to_owned(),
            None => {
                self.parse_error = Some("No active table selected".to_owned());
                return;
            }
        };

        match (
            self.data_source.query(&target_dataset, &plan),
            self.data_source.summary(&target_dataset),
        ) {
            (Ok(result), Ok(summary)) => {
                let dataset_changed = self
                    .active_dataset
                    .as_deref()
                    .is_none_or(|cur| !result.dataset.eq_ignore_ascii_case(cur));
                self.active_dataset = Some(result.dataset.clone());
                self.active_plan = plan;
                self.query_result = result;
                self.summary = summary;
                self.parse_error = None;
                self.operation_error = None;
                self.active_edit = None;
                if dataset_changed {
                    self.selected_rows.clear();
                    self.selected_cell = None;
                    self.add_column_draft = AddColumnDraft::default();
                }
                self.sync_selection_with_result(true);

                if record_recent && !trimmed.is_empty() {
                    self.push_recent_query(trimmed.to_owned());
                    self.active_sidebar_item = ActiveSidebarItem::RecentQuery(0);
                } else if trimmed.is_empty() {
                    self.active_sidebar_item = ActiveSidebarItem::NewQuery;
                }
            }
            (Err(err), _) | (_, Err(err)) => {
                self.parse_error = Some(err.to_string());
            }
        }
    }

    fn sync_selection_with_result(&mut self, prune_rows: bool) {
        if prune_rows {
            self.selected_rows
                .retain(|id| self.query_result.rows.iter().any(|r| r.id == *id));
        }
        if let Some((row_id, col_idx)) = self.selected_cell {
            let valid = col_idx < self.query_result.columns.len()
                && self.query_result.rows.iter().any(|r| r.id == row_id);
            if !valid {
                self.selected_cell = None;
            }
        }
    }

    fn refresh_active_plan(&mut self) {
        let Some(target) = self
            .active_plan
            .dataset
            .as_deref()
            .or(self.active_dataset.as_deref())
        else {
            self.query_result = QueryResult::empty();
            self.summary = DatasetSummary::empty();
            return;
        };
        if let (Ok(result), Ok(summary)) = (
            self.data_source.query(target, &self.active_plan),
            self.data_source.summary(target),
        ) {
            self.query_result = result;
            self.summary = summary;
        }
    }

    fn toggle_sort_column(&mut self, column: String) {
        let next_dir = match &self.active_plan.sort {
            Some(existing) if existing.column.eq_ignore_ascii_case(&column) => {
                SortDirection::toggle_cycle(Some(existing.direction))
            }
            _ => Some(SortDirection::Asc),
        };
        self.active_plan.sort = next_dir.map(|direction| SortSpec { column, direction });
        self.refresh_active_plan();
    }

    fn toggle_select_all_visible(&mut self) {
        match self.select_all_state() {
            SelectAllState::Checked => {
                for row in &self.query_result.rows {
                    self.selected_rows.remove(&row.id);
                }
            }
            SelectAllState::Unchecked | SelectAllState::Indeterminate => {
                for row in &self.query_result.rows {
                    self.selected_rows.insert(row.id);
                }
            }
        }
    }

    fn push_recent_query(&mut self, query: String) {
        self.recent_queries.retain(|q| q != &query);
        self.recent_queries.insert(0, query);
        self.recent_queries.truncate(MAX_RECENT_QUERIES);
    }

    fn export_json(&mut self) {
        let selected_subset: Vec<_> = self
            .query_result
            .rows
            .iter()
            .filter(|r| self.selected_rows.contains(&r.id))
            .cloned()
            .collect();

        let export_rows = if selected_subset.is_empty() {
            self.query_result.rows.clone()
        } else {
            selected_subset
        };
        let export_count = export_rows.len();

        let payload = QueryResult {
            dataset: self.query_result.dataset.clone(),
            columns: self.query_result.columns.clone(),
            rows: export_rows,
            total_matching: self.query_result.total_matching,
            total_rows: self.query_result.total_rows,
        };

        match serde_json::to_string_pretty(&payload) {
            Ok(json) => {
                let bytes = json.len();
                self.pending_clipboard = Some(json.clone());
                self.last_exported_json = Some(json);
                self.status_message = Some(format!("Exported {export_count} rows ({bytes} B JSON)"));
                self.status_is_error = false;
            }
            Err(err) => {
                self.status_message = Some(format!("Export failed: {err}"));
                self.status_is_error = true;
            }
        }
    }

    fn active_dataset_description(&self) -> &str {
        let Some(active) = self.active_dataset.as_deref() else {
            return "No table selected. Create or import a table to begin.";
        };
        self.datasets
            .iter()
            .find(|d| d.id.eq_ignore_ascii_case(active))
            .map_or("Interactive SQLite table", |d| d.description.as_str())
    }
}

impl App for IdbxApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.render(ui);
    }
}

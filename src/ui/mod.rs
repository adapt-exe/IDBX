pub mod command_bar;
pub mod data_table;
pub mod glass_card;
pub mod icons;
pub mod rail;
pub mod sidebar;
pub mod startup;
pub mod table_builder;
pub mod theme_bridge;

use crate::data::ColumnKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RailTab {
    TableGrid,
    SqlConsole,
    AnalyticsGlass,
    ThemeStudio,
}

impl RailTab {
    pub const ALL: [Self; 4] = [
        Self::TableGrid,
        Self::SqlConsole,
        Self::AnalyticsGlass,
        Self::ThemeStudio,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::TableGrid => "Table Grid",
            Self::SqlConsole => "SQL Console",
            Self::AnalyticsGlass => "Analytics Glass",
            Self::ThemeStudio => "Theme Studio",
        }
    }

    pub fn icon(self) -> icons::IconKind {
        match self {
            Self::TableGrid => icons::IconKind::TableGrid,
            Self::SqlConsole => icons::IconKind::SwapSql,
            Self::AnalyticsGlass => icons::IconKind::Chart,
            Self::ThemeStudio => icons::IconKind::Settings,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GlassSegment {
    Overview,
    SqlPlan,
    ThemeTokens,
}

impl GlassSegment {
    pub const ALL: [Self; 3] = [Self::Overview, Self::SqlPlan, Self::ThemeTokens];

    pub fn label(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::SqlPlan => "SQL Plan",
            Self::ThemeTokens => "Theme",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SelectAllState {
    Unchecked,
    Indeterminate,
    Checked,
}

impl SelectAllState {
    pub fn from_counts(selected_visible: usize, total_visible: usize) -> Self {
        if total_visible == 0 || selected_visible == 0 {
            Self::Unchecked
        } else if selected_visible >= total_visible {
            Self::Checked
        } else {
            Self::Indeterminate
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActiveSidebarItem {
    NewTable,
    NewQuery,
    Dataset(String),
    RecentQuery(usize),
    ImportData,
    OpenSqlite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EditMove {
    Stay,
    NextRow,
    NextCol,
    PrevCol,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiAction {
    NewQuery,
    FocusCommandBar,
    ExecuteQuery(String),
    SelectDataset(String),
    SelectRecentQuery(usize),
    ClearFilter,
    ToggleSidebarCollapsed,
    SelectRailTab(RailTab),
    SelectGlassSegment(GlassSegment),
    ToggleGlassCard,
    ToggleSortColumn(String),
    ToggleRowSelection(u64),
    ToggleSelectAllVisible,
    CycleDensity,
    ReloadTheme,
    SwitchThemePreset(String),
    ExportJson,
    OpenNewTableBuilder,
    CloseNewTableBuilder,
    CreateTableFromDraft,
    PromptImportData,
    PromptOpenSqlite,
    PromptExportCsv,
    PromptExportJson,
    AddDefaultRow,
    ToggleAddColumnStrip,
    SubmitNewColumn {
        name: String,
        kind: ColumnKind,
        nullable: bool,
    },
    DeleteSelectedRows,
    SelectCell {
        row_id: u64,
        col_idx: usize,
    },
    BeginCellEdit {
        row_id: u64,
        col_idx: usize,
    },
    CommitCellEdit {
        movement: EditMove,
    },
    CancelCellEdit,
}

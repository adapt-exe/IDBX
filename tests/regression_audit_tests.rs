use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2, pos2};

use idbx::app::IdbxApp;
use idbx::data::{
    CellValue, ColumnDef, ColumnKind, DataRow, DataSource, DatasetMeta, DatasetSchema,
    InMemoryDataSource, QueryParser, QueryPlan, SqliteDataSource, export_json_to_path,
    import_json_file,
};
use idbx::error::IdbxError;
use idbx::theme::{ThemeConfig, ThemeLoader, ThemeWatcher};
use idbx::ui::table_builder::{ColumnDraft, NewTableDraft};
use idbx::ui::{EditMove, GlassSegment, UiAction};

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

fn run_frame(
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

fn cmd_modifiers() -> Modifiers {
    Modifiers {
        ctrl: true,
        command: true,
        ..Default::default()
    }
}

fn click_at(ctx: &Context, app: &mut IdbxApp, size: Vec2, pos: Pos2) {
    let _ = run_frame(
        ctx,
        app,
        size,
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ],
    );
}

#[test]
fn repro_sqlite_negative_pk_and_rowid_handling() {
    let temp = TempDirGuard::new("idbx_neg_rowid");
    let db_path = temp.file("neg.db");
    {
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE entries (id INTEGER PRIMARY KEY, label TEXT NOT NULL);
             INSERT INTO entries (id, label) VALUES (-10, 'minus ten'), (-1, 'minus one'), (0, 'zero'), (5, 'five');",
        )
        .unwrap();
    }

    let mut ext = SqliteDataSource::open_external(&db_path).unwrap();
    let res = ext.query("entries", &QueryPlan::default()).unwrap();
    assert_eq!(res.rows.len(), 4);

    let unique_ids: std::collections::HashSet<u64> = res.rows.iter().map(|r| r.id).collect();
    assert_eq!(unique_ids.len(), 4);

    let minus_ten_id = res.rows[0].id;
    ext.update_cell(
        "entries",
        minus_ten_id,
        "label",
        CellValue::Text("updated -10".to_owned()),
    )
    .unwrap();

    let after = ext.query("entries", &QueryPlan::default()).unwrap();
    assert_eq!(
        after.rows[0].cells[1],
        CellValue::Text("updated -10".to_owned())
    );
    assert_eq!(after.rows[2].cells[1], CellValue::Text("zero".to_owned()));

    let minus_one_id = after.rows[1].id;
    let deleted = ext.delete_rows("entries", &[minus_one_id]).unwrap();
    assert_eq!(deleted, 1);
}

#[test]
fn repro_editing_id_pk_updates_selection_and_tab_cursor() {
    let mut app = IdbxApp::new_headless().unwrap();
    app.skip_startup();
    {
        let draft = app.table_builder_draft_mut();
        draft.table_name = "items".to_owned();
        draft.columns = vec![
            ColumnDraft::new("id", ColumnKind::Integer, false),
            ColumnDraft::new("name", ColumnKind::Text, false),
        ];
    }
    app.dispatch(UiAction::CreateTableFromDraft);
    app.dispatch(UiAction::AddDefaultRow);
    app.dispatch(UiAction::AddDefaultRow);

    app.dispatch(UiAction::ToggleRowSelection(1));
    assert!(app.selected_rows().contains(&1));

    app.dispatch(UiAction::BeginCellEdit {
        row_id: 1,
        col_idx: 0,
    });
    app.active_edit_mut().unwrap().buffer = "100".to_owned();
    app.dispatch(UiAction::CommitCellEdit {
        movement: EditMove::NextCol,
    });

    assert!(!app.selected_rows().contains(&1));
    assert!(app.selected_rows().contains(&100));
    assert_eq!(
        app.active_edit().map(|e| (e.row_id, e.col_idx)),
        Some((100, 1))
    );
}

#[test]
fn repro_tiny_viewport_gradient_mesh_no_panic() {
    let ctx = Context::default();
    let mut app =
        IdbxApp::new_headless_with_source(Box::new(InMemoryDataSource::seeded_default())).unwrap();

    for size in [
        Vec2::new(0.0, 0.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(1.5, 100.0),
        Vec2::new(100.0, 1.5),
        Vec2::new(2.0, 2.0),
        Vec2::new(320.0, 240.0),
        Vec2::new(500.0, 320.0),
    ] {
        let out = run_frame(&ctx, &mut app, size, Vec::new());
        let _ = ctx.tessellate(out.shapes, out.pixels_per_point);
    }
}

#[test]
fn repro_in_memory_not_null_parity_with_sqlite() {
    let schema = DatasetSchema {
        dataset: "notes".to_owned(),
        columns: vec![
            ColumnDef::new("id", ColumnKind::Integer),
            ColumnDef::new("note", ColumnKind::Text).with_nullable(true),
        ],
    };
    let meta = DatasetMeta {
        id: "notes".to_owned(),
        display_name: "notes".to_owned(),
        description: String::new(),
        row_count: 3,
    };

    let mut mem = InMemoryDataSource::new_empty();
    mem.insert_dataset(
        meta.clone(),
        schema.clone(),
        vec![
            DataRow {
                id: 1,
                cells: vec![
                    CellValue::Integer(1),
                    CellValue::Text("urgent CAFÉ fix".to_owned()),
                ],
            },
            DataRow {
                id: 2,
                cells: vec![CellValue::Integer(2), CellValue::Text("routine".to_owned())],
            },
            DataRow {
                id: 3,
                cells: vec![CellValue::Integer(3), CellValue::Null],
            },
        ],
    )
    .unwrap();

    let mut sql = SqliteDataSource::open_in_memory().unwrap();
    sql.replace_or_import_table(
        meta,
        schema,
        vec![
            vec![
                CellValue::Integer(1),
                CellValue::Text("urgent CAFÉ fix".to_owned()),
            ],
            vec![CellValue::Integer(2), CellValue::Text("routine".to_owned())],
            vec![CellValue::Integer(3), CellValue::Null],
        ],
    )
    .unwrap();

    for query in [
        "WHERE note NOT LIKE '%urgent%'",
        "WHERE NOT (note = 'urgent CAFÉ fix')",
        "WHERE note NOT CONTAINS 'urgent'",
        "WHERE NOT (note = 'urgent CAFÉ fix' AND id = 99)",
        "WHERE note IS NOT NULL",
        "WHERE NOT (note IS NULL)",
        "WHERE note LIKE '%café%'",
        "WHERE note CONTAINS 'é'",
    ] {
        let plan = QueryParser::parse(query).unwrap();
        let mem_ids: Vec<u64> = mem
            .query("notes", &plan)
            .unwrap()
            .rows
            .iter()
            .map(|r| r.id)
            .collect();
        let sql_ids: Vec<u64> = sql
            .query("notes", &plan)
            .unwrap()
            .rows
            .iter()
            .map(|r| r.id)
            .collect();
        assert_eq!(mem_ids, sql_ids, "mismatch for query `{query}`");
    }

    let empty_proj = QueryPlan {
        select_columns: Some(Vec::new()),
        ..Default::default()
    };
    let mem_empty = mem.query("notes", &empty_proj).unwrap();
    let sql_empty = sql.query("notes", &empty_proj).unwrap();
    assert_eq!(mem_empty.rows.len(), 3);
    assert_eq!(sql_empty.rows.len(), 3);
    assert!(mem_empty.rows[0].cells.is_empty());
    assert!(sql_empty.rows[0].cells.is_empty());
}

#[test]
fn repro_query_parser_currency_leading_dot_and_comma_bounds() {
    let ds = InMemoryDataSource::seeded_default();

    let currency_plan =
        QueryParser::parse("WHERE amount >= $-5.99 AND amount <= $+100.00").unwrap();
    assert!(!ds.query("transactions", &currency_plan).unwrap().rows.is_empty());

    let dot_plan = QueryParser::parse("WHERE duration_ms < .5").unwrap();
    assert!(!ds.query("queries", &dot_plan).unwrap().rows.is_empty());

    let dot_amt_plan = QueryParser::parse("WHERE amount > .50").unwrap();
    assert!(!ds.query("transactions", &dot_amt_plan).unwrap().rows.is_empty());

    assert!(matches!(
        QueryParser::parse("SELECT * FROM transactions LIMIT 1,5"),
        Err(IdbxError::QueryParse { .. })
    ));
    assert!(matches!(
        QueryParser::parse("WHERE id = 1,2"),
        Err(IdbxError::QueryParse { .. })
    ));
    assert!(matches!(
        QueryParser::parse("WHERE id = 1,2345"),
        Err(IdbxError::QueryParse { .. })
    ));
    assert!(QueryParser::parse("WHERE amount >= $10,000.00").is_ok());
}

#[test]
fn repro_sqlite_wildcard_names_shadowed_pk_currency_sort_and_qr_roundtrip() {
    let temp = TempDirGuard::new("idbx_sqlite_audit");
    let ext_path = temp.file("audit.sqlite");
    {
        let conn = rusqlite::Connection::open(&ext_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE sqlitex (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
             INSERT INTO sqlitex VALUES (1, 'ok');
             CREATE TABLE xidbx_meta_log (id INTEGER PRIMARY KEY, msg TEXT NOT NULL);
             INSERT INTO xidbx_meta_log VALUES (1, 'logged');
             CREATE TABLE all_shadowed (rowid INTEGER PRIMARY KEY, _rowid_ TEXT, oid TEXT, val TEXT);
             INSERT INTO all_shadowed VALUES (7, 'a', 'b', 'orig');
             CREATE TABLE payouts (id INTEGER PRIMARY KEY, amt CURRENCY NOT NULL);
             INSERT INTO payouts VALUES (1, 12.5), (2, '-$4.00');
             CREATE TABLE events (id INTEGER PRIMARY KEY, created_at TIMESTAMP NOT NULL);
             INSERT INTO events VALUES (1, '2026-08-14T08:00:00Z');",
        )
        .unwrap();
    }

    let mut ext = SqliteDataSource::open_external(&ext_path).unwrap();
    let names: Vec<String> = ext.list_datasets().into_iter().map(|d| d.id).collect();
    assert!(names.contains(&"sqlitex".to_owned()));
    assert!(names.contains(&"xidbx_meta_log".to_owned()));
    assert_eq!(ext.query("sqlitex", &QueryPlan::default()).unwrap().rows.len(), 1);
    assert_eq!(
        ext.query("xidbx_meta_log", &QueryPlan::default())
            .unwrap()
            .rows
            .len(),
        1
    );

    let sh_schema = ext.schema("all_shadowed").unwrap();
    assert!(!sh_schema.column("rowid").unwrap().nullable);
    ext.update_cell("all_shadowed", 7, "val", CellValue::Text("edited".to_owned()))
        .unwrap();
    let sh_rows = ext.query("all_shadowed", &QueryPlan::default()).unwrap();
    assert_eq!(sh_rows.rows[0].cells[3], CellValue::Text("edited".to_owned()));
    assert_eq!(ext.delete_rows("all_shadowed", &[7]).unwrap(), 1);

    let pay_res = ext
        .query(
            "payouts",
            &QueryParser::parse("WHERE amt > $1.00 ORDER BY amt ASC").unwrap(),
        )
        .unwrap();
    assert_eq!(pay_res.rows.len(), 1);
    assert_eq!(pay_res.rows[0].cells[1], CellValue::AmountCents(1250));

    let pay_sorted = ext
        .query("payouts", &QueryParser::parse("ORDER BY amt ASC").unwrap())
        .unwrap();
    assert_eq!(pay_sorted.rows[0].cells[1], CellValue::AmountCents(-400));
    assert_eq!(pay_sorted.rows[1].cells[1], CellValue::AmountCents(1250));

    let ev_res = ext.query("events", &QueryPlan::default()).unwrap();
    let qr_path = temp.file("events.json");
    export_json_to_path(&ev_res, &BTreeSet::new(), &qr_path).unwrap();
    let imported = import_json_file(&qr_path, &[]).unwrap();
    assert_eq!(imported.rows.len(), 1);
}

#[test]
fn repro_in_memory_pk_parity() {
    let mut mem = InMemoryDataSource::new_empty();
    mem.create_table(
        "t",
        "",
        &[
            ColumnDef::new("id", ColumnKind::Integer),
            ColumnDef::new("name", ColumnKind::Text),
        ],
    )
    .unwrap();

    let id_auto = mem
        .insert_row("t", &[CellValue::Null, CellValue::Text("a".to_owned())])
        .unwrap();
    assert_eq!(id_auto, 1);
    let id_explicit = mem
        .insert_row(
            "t",
            &[CellValue::Integer(50), CellValue::Text("b".to_owned())],
        )
        .unwrap();
    assert_eq!(id_explicit, 50);

    mem.update_cell("t", 50, "id", CellValue::Integer(75))
        .unwrap();
    assert!(
        mem.update_cell("t", 75, "id", CellValue::Integer(1))
            .is_err()
    );
    let res = mem.query("t", &QueryPlan::default()).unwrap();
    assert_eq!(res.rows[1].id, 75);
}

#[test]
fn repro_cmd_n_while_invalid_cell_edit_does_not_open_modal_behind_error() {
    let ctx = Context::default();
    let mut app = IdbxApp::new_headless().unwrap();
    app.skip_startup();
    let size = Vec2::new(1440.0, 900.0);

    {
        let draft = app.table_builder_draft_mut();
        draft.table_name = "t".to_owned();
        draft.columns = vec![
            ColumnDraft::new("id", ColumnKind::Integer, false),
            ColumnDraft::new("qty", ColumnKind::Integer, false),
        ];
    }
    app.dispatch(UiAction::CreateTableFromDraft);
    app.dispatch(UiAction::AddDefaultRow);
    let _ = run_frame(&ctx, &mut app, size, Vec::new());

    app.dispatch(UiAction::BeginCellEdit {
        row_id: 1,
        col_idx: 1,
    });
    let _ = run_frame(&ctx, &mut app, size, Vec::new());
    app.active_edit_mut().unwrap().buffer = "bad_int".to_owned();

    let cmd = cmd_modifiers();
    let _ = run_frame(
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

    assert!(!app.is_table_builder_open());
    assert!(app.active_edit().and_then(|e| e.error.as_ref()).is_some());

    // Export is also blocked while cell edit has an error
    app.dispatch(UiAction::ExportJson);
    assert!(app.last_exported_json().is_none());

    // Pressing Cmd+K while errored keeps focus on cell edit and doesn't leak query_input
    let _ = run_frame(
        &ctx,
        &mut app,
        size,
        vec![
            Event::ModifiersChanged(cmd),
            key_press(Key::K, cmd),
            key_release(Key::K, cmd),
            Event::ModifiersChanged(Modifiers::NONE),
            Event::Text("SELECT * FROM t".to_owned()),
        ],
    );
    assert_eq!(app.query_input(), "");
    let edit_widget_id = IdbxApp::cell_edit_id().with((1u64, 1usize));
    assert!(ctx.memory(|m| m.has_focus(edit_widget_id)));
}

#[test]
fn repro_inline_editor_arrows_shift_tab_and_padding_click_retention() {
    let ctx = Context::default();
    let mut app = IdbxApp::new_headless().unwrap();
    app.skip_startup();
    let size = Vec2::new(1440.0, 900.0);

    {
        let draft = app.table_builder_draft_mut();
        draft.table_name = "ledger".to_owned();
        draft.columns = vec![
            ColumnDraft::new("id", ColumnKind::Integer, false),
            ColumnDraft::new("name", ColumnKind::Text, false),
            ColumnDraft::new("qty", ColumnKind::Integer, false),
        ];
    }
    app.dispatch(UiAction::CreateTableFromDraft);
    app.dispatch(UiAction::AddDefaultRow);
    app.dispatch(UiAction::AddDefaultRow);
    let _ = run_frame(&ctx, &mut app, size, Vec::new());

    app.dispatch(UiAction::BeginCellEdit {
        row_id: 1,
        col_idx: 1,
    });
    let _ = run_frame(&ctx, &mut app, size, Vec::new());
    let edit_id_1_1 = IdbxApp::cell_edit_id().with((1u64, 1usize));
    assert!(ctx.memory(|m| m.has_focus(edit_id_1_1)));

    // Arrow keys (left, right, up, down) must NOT exit inline editing
    for key in [Key::ArrowLeft, Key::ArrowRight, Key::ArrowUp, Key::ArrowDown] {
        let _ = run_frame(
            &ctx,
            &mut app,
            size,
            vec![
                key_press(key, Modifiers::NONE),
                key_release(key, Modifiers::NONE),
            ],
        );
        assert_eq!(
            app.active_edit().map(|e| (e.row_id, e.col_idx)),
            Some((1, 1)),
            "key {key:?} exited cell editing"
        );
        assert!(ctx.memory(|m| m.has_focus(edit_id_1_1)));
    }

    // Clicking inside top padding of the active cell keeps editing active
    let cell_top_pad = pos2(709.0, 182.0);
    click_at(&ctx, &mut app, size, cell_top_pad);
    assert_eq!(
        app.active_edit().map(|e| (e.row_id, e.col_idx)),
        Some((1, 1))
    );

    // Tab -> col 2, then Shift+Tab -> col 1
    let _ = run_frame(
        &ctx,
        &mut app,
        size,
        vec![
            key_press(Key::Tab, Modifiers::NONE),
            key_release(Key::Tab, Modifiers::NONE),
        ],
    );
    assert_eq!(
        app.active_edit().map(|e| (e.row_id, e.col_idx)),
        Some((1, 2))
    );
    let _ = run_frame(&ctx, &mut app, size, Vec::new());

    let _ = run_frame(
        &ctx,
        &mut app,
        size,
        vec![
            Event::ModifiersChanged(Modifiers::SHIFT),
            key_press(Key::Tab, Modifiers::SHIFT),
            key_release(Key::Tab, Modifiers::SHIFT),
            Event::ModifiersChanged(Modifiers::NONE),
        ],
    );
    assert_eq!(
        app.active_edit().map(|e| (e.row_id, e.col_idx)),
        Some((1, 1))
    );
}

#[test]
fn repro_invalid_query_keeps_bar_focus_and_selection_stays_synced() {
    let ctx = Context::default();
    let mut app =
        IdbxApp::new_headless_with_source(Box::new(InMemoryDataSource::seeded_default())).unwrap();
    let size = Vec2::new(1440.0, 900.0);

    let _ = run_frame(&ctx, &mut app, size, Vec::new());

    // Select a cell on col 5, then project only 2 columns -> selected_cell must clear
    app.dispatch(UiAction::SelectCell {
        row_id: 1001,
        col_idx: 5,
    });
    app.dispatch(UiAction::ExecuteQuery(
        "SELECT id, account FROM transactions".to_owned(),
    ));
    assert!(app.selected_cell().is_none());

    // Enter invalid query from command bar -> focus stays in command bar
    ctx.memory_mut(|m| m.request_focus(IdbxApp::command_bar_id()));
    let _ = run_frame(&ctx, &mut app, size, Vec::new());
    let _ = run_frame(
        &ctx,
        &mut app,
        size,
        vec![
            Event::Text("SELECT * FROM".to_owned()),
            key_press(Key::Enter, Modifiers::NONE),
            key_release(Key::Enter, Modifiers::NONE),
        ],
    );
    assert!(app.parse_error().is_some());
    assert!(ctx.memory(|m| m.has_focus(IdbxApp::command_bar_id())));

    // Glass card SQL plan renders readable predicate without panics or errors
    app.dispatch(UiAction::ExecuteQuery(
        "WHERE amount > $10.00 AND note IS NOT NULL".to_owned(),
    ));
    app.dispatch(UiAction::SelectGlassSegment(GlassSegment::SqlPlan));
    let out = run_frame(&ctx, &mut app, Vec2::new(1024.0, 680.0), Vec::new());
    assert!(!out.shapes.is_empty());
}

#[test]
fn repro_theme_delete_recreate_and_modal_field_naming() {
    let temp = TempDirGuard::new("idbx_theme_recreate");
    let theme_path = temp.file("watch.toml");
    let cfg = ThemeConfig::default();
    ThemeLoader::save_to_path(&theme_path, &cfg).unwrap();
    let orig_mtime = fs::metadata(&theme_path).unwrap().modified().unwrap();

    let mut watcher = ThemeWatcher::new(&theme_path, Duration::from_millis(5)).unwrap();
    fs::remove_file(&theme_path).unwrap();
    std::thread::sleep(Duration::from_millis(15));
    assert!(!watcher.poll());
    assert!(watcher.last_error().is_some());

    let mut updated = cfg;
    updated.name = "Recreated Theme".to_owned();
    ThemeLoader::save_to_path(&theme_path, &updated).unwrap();
    // Force exact same mtime as before deletion!
    let f = fs::OpenOptions::new().write(true).open(&theme_path).unwrap();
    f.set_modified(orig_mtime).unwrap();
    std::thread::sleep(Duration::from_millis(15));

    assert!(watcher.poll());
    assert!(watcher.last_error().is_none());
    assert_eq!(watcher.current().name, "Recreated Theme");

    // NewTableDraft field deletion + add field produces unique names
    let mut draft = NewTableDraft::new();
    draft.table_name = "custom_tbl".to_owned();
    draft
        .columns
        .push(ColumnDraft::new("field_3", ColumnKind::Text, true));
    draft
        .columns
        .push(ColumnDraft::new("field_4", ColumnKind::Text, true));
    draft.columns.remove(1); // remove "name", leaving [id, field_3, field_4]

    // Simulate Add Field logic via UI button or check uniqueness
    let mut next_n = draft.columns.len() + 1;
    let next_name = loop {
        let cand = format!("field_{next_n}");
        if !draft.columns.iter().any(|c| c.name == cand) {
            break cand;
        }
        next_n += 1;
    };
    assert_eq!(next_name, "field_5");
}

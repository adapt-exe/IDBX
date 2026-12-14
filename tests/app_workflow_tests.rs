use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, Vec2, pos2};

use idbx::app::IdbxApp;
use idbx::data::{CellValue, ColumnKind, SqliteDataSource};
use idbx::theme::{ThemeConfig, ThemeWatcher};
use idbx::ui::startup::{StartupPhase, StartupState, loading_layout_metrics, show_at};
use idbx::ui::table_builder::ColumnDraft;
use idbx::ui::{EditMove, UiAction};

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

#[test]
fn startup_phase_transitions_and_empty_workspace_onboarding() {
    let mut state = StartupState::with_duration(Duration::from_millis(20));
    assert_eq!(state.phase(), StartupPhase::Loading);
    assert!(!state.is_ready());

    let t1 = Instant::now() + Duration::from_millis(25);
    assert!(state.tick(t1));
    assert_eq!(state.phase(), StartupPhase::Ready);
    assert!(state.is_ready());

    let mut manual = StartupState::new();
    assert_eq!(manual.phase(), StartupPhase::Loading);
    manual.advance();
    assert_eq!(manual.phase(), StartupPhase::Ready);

    let ctx = Context::default();
    let mut app = IdbxApp::new_headless().unwrap();
    let size = Vec2::new(1440.0, 900.0);

    assert_eq!(app.startup_phase(), StartupPhase::Loading);
    assert!(app.datasets().is_empty());
    assert!(app.active_dataset().is_none());
    assert!(app.recent_queries().is_empty());

    let splash_out = run_frame(&ctx, &mut app, size, Vec::new());
    assert!(!splash_out.shapes.is_empty());
    assert_eq!(app.startup_phase(), StartupPhase::Loading);

    let _ = run_frame(
        &ctx,
        &mut app,
        size,
        vec![
            key_press(Key::Enter, Modifiers::NONE),
            key_release(Key::Enter, Modifiers::NONE),
        ],
    );
    assert_eq!(app.startup_phase(), StartupPhase::Ready);

    let empty_out = run_frame(&ctx, &mut app, size, Vec::new());
    assert!(!empty_out.shapes.is_empty());
    assert!(app.active_dataset().is_none());
}

fn collect_shape_texts(shape: &Shape, out: &mut Vec<(String, Rect)>) {
    match shape {
        Shape::Text(text_shape) => {
            out.push((
                text_shape.galley.text().to_owned(),
                text_shape.visual_bounding_rect(),
            ));
        }
        Shape::Vec(shapes) => {
            for inner in shapes {
                collect_shape_texts(inner, out);
            }
        }
        _ => {}
    }
}

fn collect_foreground_bounds(shape: &Shape, out: &mut Vec<Rect>) {
    match shape {
        Shape::Text(text_shape) => out.push(text_shape.visual_bounding_rect()),
        Shape::LineSegment { points, stroke } => {
            if !stroke.is_empty() {
                out.push(Rect::from_two_pos(points[0], points[1]).expand(stroke.width * 0.5));
            }
        }
        Shape::Path(path_shape) => out.push(path_shape.visual_bounding_rect()),
        Shape::Vec(shapes) => {
            for inner in shapes {
                collect_foreground_bounds(inner, out);
            }
        }
        _ => {}
    }
}

fn assert_no_card_border_and_unclipped(output: &egui::FullOutput, size: Vec2) {
    let screen = Rect::from_min_size(Pos2::ZERO, size);
    for clipped in &output.shapes {
        if let Shape::Rect(rect_shape) = &clipped.shape {
            assert_eq!(rect_shape.stroke.width, 0.0);
        }
        let mut bounds = Vec::new();
        collect_foreground_bounds(&clipped.shape, &mut bounds);
        for rect in bounds {
            assert!(
                screen.contains_rect(rect),
                "shape bounds {rect:?} exceed screen {screen:?}"
            );
            assert!(
                clipped.clip_rect.contains_rect(rect),
                "shape bounds {rect:?} clipped by {:?}",
                clipped.clip_rect
            );
        }
    }
}

fn extract_texts(output: &egui::FullOutput) -> Vec<(String, Rect)> {
    let mut texts = Vec::new();
    for clipped in &output.shapes {
        collect_shape_texts(&clipped.shape, &mut texts);
    }
    texts
}

fn find_text_color(shape: &Shape, target: &str) -> Option<egui::Color32> {
    match shape {
        Shape::Text(text_shape) if text_shape.galley.text() == target => {
            let color = text_shape.override_text_color.unwrap_or(text_shape.fallback_color);
            if color != egui::Color32::PLACEHOLDER {
                Some(color)
            } else {
                text_shape
                    .galley
                    .job
                    .sections
                    .first()
                    .map(|s| s.format.color)
            }
        }
        Shape::Vec(shapes) => shapes.iter().find_map(|s| find_text_color(s, target)),
        _ => None,
    }
}

fn assert_tessellates_cleanly(ctx: &Context, output: &egui::FullOutput) {
    let primitives = ctx.tessellate(output.shapes.clone(), output.pixels_per_point);
    assert!(!primitives.is_empty());
    for prim in primitives {
        if let egui::epaint::Primitive::Mesh(mesh) = prim.primitive {
            let v_count = mesh.vertices.len();
            assert!(v_count > 0);
            for v in &mesh.vertices {
                assert!(v.pos.x.is_finite() && v.pos.y.is_finite());
            }
            for &idx in &mesh.indices {
                assert!((idx as usize) < v_count);
            }
        }
    }
}

fn find_text_rect(texts: &[(String, Rect)], target: &str) -> Rect {
    texts
        .iter()
        .find(|(t, _)| t == target)
        .map(|(_, r)| *r)
        .unwrap_or_else(|| panic!("missing text '{target}'"))
}

fn cancel_text_color(output: &egui::FullOutput) -> egui::Color32 {
    output
        .shapes
        .iter()
        .find_map(|c| find_text_color(&c.shape, "CANCEL"))
        .unwrap()
}

#[test]
fn startup_loading_fade_in_render_without_clipping_and_cancel() {
    let mut default_state = StartupState::new();
    let base = default_state.started_at();
    assert_eq!(default_state.phase(), StartupPhase::Loading);
    assert_eq!(default_state.loading_progress(base), 0.0);
    assert_eq!(default_state.fade_in_alpha(base), 0.0);
    let mid_fade = default_state.fade_in_alpha(base + Duration::from_millis(300));
    assert!(mid_fade > 0.0 && mid_fade < 1.0);
    assert_eq!(
        default_state.fade_in_alpha(base + Duration::from_millis(750)),
        1.0
    );

    assert!(!default_state.tick(base + Duration::from_millis(1600)));
    assert!((default_state.loading_progress(base + Duration::from_millis(1600)) - 0.5).abs() < 0.01);
    assert!(!default_state.tick(base + Duration::from_millis(2800)));
    assert!(default_state.tick(base + Duration::from_millis(3205)));
    assert_eq!(default_state.phase(), StartupPhase::Ready);
    assert_eq!(
        default_state.loading_progress(base + Duration::from_millis(3400)),
        1.0
    );

    let (min_left, min_right, _) =
        loading_layout_metrics(Rect::from_min_size(Pos2::ZERO, Vec2::new(500.0, 400.0)));
    assert!((min_right - min_left - 220.0).abs() < 0.01);
    let (max_left, max_right, _) =
        loading_layout_metrics(Rect::from_min_size(Pos2::ZERO, Vec2::new(2560.0, 1440.0)));
    assert!((max_right - max_left - 400.0).abs() < 0.01);

    let viewports = [Vec2::new(1024.0, 680.0), Vec2::new(1440.0, 900.0)];

    for size in viewports {
        let screen_rect = Rect::from_min_size(Pos2::ZERO, size);
        let (left_x, right_x, line_y) = loading_layout_metrics(screen_rect);
        let track_w = right_x - left_x;
        assert!((220.0..=400.0).contains(&track_w));
        assert!(left_x > 0.0 && right_x < size.x);

        let ctx = Context::default();
        let mut app = IdbxApp::new_headless().unwrap();
        assert_eq!(app.startup_phase(), StartupPhase::Loading);

        let loading_out = run_frame(&ctx, &mut app, size, Vec::new());
        assert!(!loading_out.shapes.is_empty());
        assert_no_card_border_and_unclipped(&loading_out, size);
        assert_tessellates_cleanly(&ctx, &loading_out);
        let loading_texts = extract_texts(&loading_out);
        assert!(loading_texts.iter().any(|(t, _)| t == "REMAINING"));
        assert!(loading_texts.iter().any(|(t, _)| t == "CANCEL"));
        assert!(loading_texts.iter().any(|(t, _)| t.ends_with('%')));
        assert!(!loading_texts.iter().any(|(t, _)| t == "Welcome"));

        let theme = app.theme().clone();
        let mut anim_state = StartupState::with_fade_duration(
            Duration::from_millis(3200),
            Duration::from_millis(750),
        );
        let t_loading_start = anim_state.started_at();
        assert_eq!(anim_state.phase(), StartupPhase::Loading);
        assert_eq!(anim_state.loading_progress(t_loading_start), 0.0);

        let fade_samples = [
            (Duration::from_millis(0), 0_u8),
            (Duration::from_millis(300), 1_u8),
            (Duration::from_millis(750), 200_u8),
        ];
        let mut prev_rem_alpha = None;
        let mut prev_rem_y = None;
        for (offset, min_alpha) in fade_samples {
            let now = t_loading_start + offset;
            let input = RawInput {
                screen_rect: Some(screen_rect),
                focused: true,
                ..Default::default()
            };
            let mut fade_out = ctx.run_ui(input, |ui| {
                show_at(ui, &mut anim_state, &theme, now);
            });
            fade_out.textures_delta.clear();
            let rem_col = fade_out
                .shapes
                .iter()
                .find_map(|c| find_text_color(&c.shape, "REMAINING"))
                .unwrap();
            let rem_rect = find_text_rect(&extract_texts(&fade_out), "REMAINING");
            assert!(rem_col.a() >= min_alpha);
            if let Some(prev_a) = prev_rem_alpha {
                assert!(rem_col.a() > prev_a);
            }
            if let Some(prev_y) = prev_rem_y {
                assert!(rem_rect.top() <= prev_y);
            }
            prev_rem_alpha = Some(rem_col.a());
            prev_rem_y = Some(rem_rect.top());
        }

        let samples = [
            (Duration::from_millis(800), 0.25_f32, "75%"),
            (Duration::from_millis(1600), 0.50_f32, "50%"),
            (Duration::from_millis(2400), 0.75_f32, "25%"),
            (Duration::from_millis(3190), 3190.0_f32 / 3200.0_f32, "0%"),
        ];
        let mut prev_label_x = f32::NEG_INFINITY;

        for (offset, expected_progress, expected_pct) in samples {
            let now = t_loading_start + offset;
            let p = anim_state.loading_progress(now);
            assert!((p - expected_progress).abs() < 0.001 && (0.0..=1.0).contains(&p));

            let input = RawInput {
                screen_rect: Some(screen_rect),
                focused: true,
                ..Default::default()
            };
            let mut anim_out = ctx.run_ui(input, |ui| {
                show_at(ui, &mut anim_state, &theme, now);
            });
            anim_out.textures_delta.clear();

            assert!(!anim_out.shapes.is_empty());
            assert_no_card_border_and_unclipped(&anim_out, size);
            assert_tessellates_cleanly(&ctx, &anim_out);
            let texts = extract_texts(&anim_out);
            let pct_rect = find_text_rect(&texts, expected_pct);
            let rem_rect = find_text_rect(&texts, "REMAINING");
            let cancel_rect = find_text_rect(&texts, "CANCEL");
            let stem_top_y = line_y - 15.5;
            assert!(pct_rect.bottom() < rem_rect.top());
            assert!(rem_rect.bottom() <= stem_top_y);
            assert!(cancel_rect.top() > line_y + 4.5);
            assert!(!pct_rect.intersects(cancel_rect));
            assert!(!rem_rect.intersects(cancel_rect));
            assert!(pct_rect.center().x >= prev_label_x);
            prev_label_x = pct_rect.center().x;
        }

        let t_done = t_loading_start + Duration::from_millis(3200);
        assert_eq!(anim_state.loading_progress(t_done), 1.0);
        assert!(anim_state.tick(t_done));
        assert_eq!(anim_state.phase(), StartupPhase::Ready);

        let mut ready_state = StartupState::ready();
        let ready_input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events: vec![
                key_press(Key::Enter, Modifiers::NONE),
                key_release(Key::Enter, Modifiers::NONE),
            ],
            focused: true,
            ..Default::default()
        };
        let _ = ctx.run_ui(ready_input, |ui| {
            show_at(ui, &mut ready_state, &theme, Instant::now());
            assert!(ui.ctx().input(|i| i.key_pressed(Key::Enter)));
        });

        let mut space_app = IdbxApp::new_headless().unwrap();
        space_app.dispatch(UiAction::OpenNewTableBuilder);
        {
            let draft = space_app.table_builder_draft_mut();
            draft.table_name = "startup_check".to_owned();
            draft.columns = vec![ColumnDraft::new("id", ColumnKind::Integer, false)];
        }
        space_app.dispatch(UiAction::CreateTableFromDraft);
        space_app.dispatch(UiAction::AddDefaultRow);
        space_app.dispatch(UiAction::SelectCell {
            row_id: 1,
            col_idx: 0,
        });
        assert_eq!(space_app.startup_phase(), StartupPhase::Loading);
        let _ = run_frame(
            &ctx,
            &mut space_app,
            size,
            vec![
                key_press(Key::Enter, Modifiers::NONE),
                key_release(Key::Enter, Modifiers::NONE),
                key_press(Key::Space, Modifiers::NONE),
                Event::Text(" ".to_owned()),
                key_release(Key::Space, Modifiers::NONE),
            ],
        );
        assert_eq!(space_app.startup_phase(), StartupPhase::Ready);
        assert!(space_app.active_edit().is_none());

        let mut esc_app = IdbxApp::new_headless().unwrap();
        assert_eq!(esc_app.startup_phase(), StartupPhase::Loading);
        let _ = run_frame(
            &ctx,
            &mut esc_app,
            size,
            vec![
                key_press(Key::Escape, Modifiers::NONE),
                key_release(Key::Escape, Modifiers::NONE),
            ],
        );
        assert_eq!(esc_app.startup_phase(), StartupPhase::Ready);

        let mut click_app = IdbxApp::new_headless().unwrap();
        for idx in 1..=12 {
            let draft = click_app.table_builder_draft_mut();
            draft.table_name = format!("t_{idx}");
            draft.columns = vec![ColumnDraft::new("id", ColumnKind::Integer, false)];
            click_app.dispatch(UiAction::CreateTableFromDraft);
        }
        click_app.dispatch(UiAction::SelectDataset("t_1".to_owned()));
        *click_app.startup_state_mut() =
            StartupState::with_fade_duration(Duration::from_millis(3200), Duration::ZERO);
        assert_eq!(click_app.startup_phase(), StartupPhase::Loading);
        let idle_out = run_frame(&ctx, &mut click_app, size, Vec::new());
        let idle_cancel_col = cancel_text_color(&idle_out);

        let cancel_pos = pos2(left_x + 18.0, line_y + 18.0);
        let hover_out = run_frame(
            &ctx,
            &mut click_app,
            size,
            vec![Event::PointerMoved(cancel_pos)],
        );
        let hover_cancel_col = cancel_text_color(&hover_out);
        assert!(hover_cancel_col.a() > idle_cancel_col.a());
        assert_eq!(click_app.startup_phase(), StartupPhase::Loading);

        click_at(&ctx, &mut click_app, size, cancel_pos);
        assert_eq!(click_app.startup_phase(), StartupPhase::Ready);
        assert_eq!(click_app.active_dataset(), Some("t_1"));
        let ready_after_cancel = run_frame(&ctx, &mut click_app, size, Vec::new());
        assert!(!ready_after_cancel.shapes.is_empty());
    }
}

#[test]
fn table_builder_add_row_add_column_inline_edit_and_delete_workflow() {
    let ctx = Context::default();
    let mut app = IdbxApp::new_headless().unwrap();
    app.skip_startup();
    let size = Vec2::new(1440.0, 900.0);

    app.dispatch(UiAction::OpenNewTableBuilder);
    assert!(app.is_table_builder_open());
    let modal_out = run_frame(&ctx, &mut app, size, Vec::new());
    assert!(!modal_out.shapes.is_empty());

    app.dispatch(UiAction::CreateTableFromDraft);
    assert!(app.is_table_builder_open());
    assert!(app.table_builder_draft().error.is_some());

    {
        let draft = app.table_builder_draft_mut();
        draft.table_name = "expenses".to_owned();
        draft.description = "Operational expenses".to_owned();
        draft.columns = vec![
            ColumnDraft::new("id", ColumnKind::Integer, false),
            ColumnDraft::new("vendor", ColumnKind::Text, false),
            ColumnDraft::new("amount", ColumnKind::AmountCents, false),
            ColumnDraft::new("paid", ColumnKind::Boolean, false),
        ];
    }
    app.dispatch(UiAction::CreateTableFromDraft);
    assert!(!app.is_table_builder_open());
    assert_eq!(app.active_dataset(), Some("expenses"));
    assert_eq!(app.datasets().len(), 1);
    assert!(app.query_result().rows.is_empty());

    let empty_table_out = run_frame(&ctx, &mut app, size, Vec::new());
    assert!(!empty_table_out.shapes.is_empty());

    app.dispatch(UiAction::AddDefaultRow);
    app.dispatch(UiAction::AddDefaultRow);
    assert_eq!(app.query_result().rows.len(), 2);
    assert_eq!(app.query_result().rows[0].id, 1);
    assert_eq!(app.query_result().rows[1].id, 2);

    app.dispatch(UiAction::SelectCell {
        row_id: 1,
        col_idx: 1,
    });
    assert_eq!(app.selected_cell(), Some((1, 1)));

    app.dispatch(UiAction::BeginCellEdit {
        row_id: 1,
        col_idx: 1,
    });
    assert!(app.active_edit().is_some());
    let _ = run_frame(&ctx, &mut app, size, Vec::new());

    app.active_edit_mut().unwrap().buffer = "Helios Cloud".to_owned();
    app.dispatch(UiAction::CommitCellEdit {
        movement: EditMove::NextCol,
    });
    assert_eq!(
        app.query_result().rows[0].cells[1],
        CellValue::Text("Helios Cloud".to_owned())
    );
    assert_eq!(app.selected_cell(), Some((1, 2)));
    assert_eq!(
        app.active_edit().map(|e| (e.row_id, e.col_idx)),
        Some((1, 2))
    );

    app.active_edit_mut().unwrap().buffer = "12.345".to_owned();
    app.dispatch(UiAction::CommitCellEdit {
        movement: EditMove::NextCol,
    });
    assert!(app.active_edit().is_some());
    assert!(app.active_edit().unwrap().error.is_some());
    assert_eq!(app.query_result().rows[0].cells[2], CellValue::AmountCents(0));

    app.active_edit_mut().unwrap().buffer = "+$240.50".to_owned();
    app.dispatch(UiAction::CommitCellEdit {
        movement: EditMove::PrevCol,
    });
    assert_eq!(
        app.query_result().rows[0].cells[2],
        CellValue::AmountCents(24_050)
    );
    assert_eq!(app.summary().net_amount_cents, 24_050);
    assert_eq!(
        app.active_edit().map(|e| (e.row_id, e.col_idx)),
        Some((1, 1))
    );

    app.dispatch(UiAction::CancelCellEdit);
    assert!(app.active_edit().is_none());

    app.dispatch(UiAction::BeginCellEdit {
        row_id: 1,
        col_idx: 1,
    });
    app.active_edit_mut().unwrap().buffer = "Helios Compute".to_owned();
    app.dispatch(UiAction::CommitCellEdit {
        movement: EditMove::NextRow,
    });
    assert!(app.active_edit().is_none());
    assert_eq!(app.selected_cell(), Some((2, 1)));
    assert_eq!(
        app.query_result().rows[0].cells[1],
        CellValue::Text("Helios Compute".to_owned())
    );

    app.dispatch(UiAction::ToggleAddColumnStrip);
    assert!(app.add_column_draft().open);
    let _ = run_frame(&ctx, &mut app, size, Vec::new());

    app.dispatch(UiAction::SubmitNewColumn {
        name: "vendor".to_owned(),
        kind: ColumnKind::Text,
        nullable: true,
    });
    assert!(app.add_column_draft().error.is_some());

    app.dispatch(UiAction::SubmitNewColumn {
        name: "category".to_owned(),
        kind: ColumnKind::Text,
        nullable: true,
    });
    assert!(!app.add_column_draft().open);
    assert_eq!(app.query_result().columns.len(), 5);

    app.dispatch(UiAction::ToggleRowSelection(2));
    app.dispatch(UiAction::DeleteSelectedRows);
    assert_eq!(app.query_result().rows.len(), 1);
    assert!(app.selected_rows().is_empty());

    let final_out = run_frame(&ctx, &mut app, size, Vec::new());
    assert!(!final_out.shapes.is_empty());
}

#[test]
fn app_persists_sqlite_imports_csv_json_and_opens_external_db() {
    let temp = TempDirGuard::new("idbx_app_sqlite_io");
    let db_path = temp.file("app_workspace.db");
    let csv_path = temp.file("leads.csv");
    let json_path = temp.file("metrics.json");
    let ext_db_path = temp.file("external.db");

    fs::write(
        &csv_path,
        "id,company,deal_value,active\n1,Northstar,$1500.00,true\n2,Meridian,$420.50,false\n",
    )
    .unwrap();
    fs::write(
        &json_path,
        r#"[{"metric":"latency_ms","value":12.4},{"metric":"uptime_pct","value":99.9}]"#,
    )
    .unwrap();

    {
        let conn = rusqlite::Connection::open(&ext_db_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE employees (id INTEGER PRIMARY KEY, full_name TEXT NOT NULL);
             INSERT INTO employees (id, full_name) VALUES (1, 'Ada Lovelace');",
        )
        .unwrap();
    }

    {
        let watcher = ThemeWatcher::with_fallback(
            "theme.toml",
            Duration::from_millis(250),
            ThemeConfig::default(),
        )
        .unwrap();
        let ds = SqliteDataSource::open(&db_path).unwrap();
        let mut app = IdbxApp::new(watcher, Box::new(ds)).unwrap();
        app.skip_startup();

        let csv_ds = app.import_data_from_path(&csv_path).unwrap();
        assert_eq!(csv_ds, "leads");
        assert_eq!(app.active_dataset(), Some("leads"));
        assert_eq!(app.query_result().rows.len(), 2);

        let json_ds = app.import_data_from_path(&json_path).unwrap();
        assert_eq!(json_ds, "metrics");
        assert_eq!(app.active_dataset(), Some("metrics"));

        let out_csv = temp.file("out_metrics.csv");
        let out_json = temp.file("out_metrics.json");
        assert_eq!(app.export_csv_to_path(&out_csv).unwrap(), 2);
        assert_eq!(app.export_json_to_path(&out_json).unwrap(), 2);
        assert!(out_csv.is_file());
        assert!(out_json.is_file());
    }

    let watcher = ThemeWatcher::with_fallback(
        "theme.toml",
        Duration::from_millis(250),
        ThemeConfig::default(),
    )
    .unwrap();
    let reopened = SqliteDataSource::open(&db_path).unwrap();
    let mut app = IdbxApp::new(watcher, Box::new(reopened)).unwrap();
    app.skip_startup();

    assert_eq!(app.datasets().len(), 2);
    app.dispatch(UiAction::SelectDataset("leads".to_owned()));
    assert_eq!(app.query_result().rows.len(), 2);
    assert_eq!(app.summary().positive_amount_sum_cents, 192_050);

    app.dispatch(UiAction::ExecuteQuery("WHERE active = true".to_owned()));
    assert_eq!(app.recent_queries().len(), 1);

    app.open_sqlite_from_path(&ext_db_path).unwrap();
    assert_eq!(app.active_dataset(), Some("employees"));
    assert_eq!(app.query_result().rows.len(), 1);
    assert!(app.recent_queries().is_empty());
}

#[test]
fn inline_cell_editor_keyboard_events_in_egui_frame() {
    let ctx = Context::default();
    let mut app = IdbxApp::new_headless().unwrap();
    app.skip_startup();
    let size = Vec2::new(1440.0, 900.0);

    {
        let draft = app.table_builder_draft_mut();
        draft.table_name = "contacts".to_owned();
        draft.columns = vec![
            ColumnDraft::new("id", ColumnKind::Integer, false),
            ColumnDraft::new("name", ColumnKind::Text, false),
            ColumnDraft::new("score", ColumnKind::Integer, false),
        ];
    }
    app.dispatch(UiAction::CreateTableFromDraft);
    app.dispatch(UiAction::AddDefaultRow);

    app.dispatch(UiAction::SelectCell {
        row_id: 1,
        col_idx: 1,
    });
    let _ = run_frame(&ctx, &mut app, size, Vec::new());

    let _ = run_frame(
        &ctx,
        &mut app,
        size,
        vec![
            key_press(Key::F2, Modifiers::NONE),
            key_release(Key::F2, Modifiers::NONE),
        ],
    );
    assert_eq!(
        app.active_edit().map(|e| (e.row_id, e.col_idx)),
        Some((1, 1))
    );

    let _ = run_frame(
        &ctx,
        &mut app,
        size,
        vec![Event::Text("Alice".to_owned())],
    );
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
        app.query_result().rows[0].cells[1],
        CellValue::Text("Alice".to_owned())
    );
    assert_eq!(
        app.active_edit().map(|e| (e.row_id, e.col_idx)),
        Some((1, 2))
    );

    let _ = run_frame(
        &ctx,
        &mut app,
        size,
        vec![
            key_press(Key::Escape, Modifiers::NONE),
            key_release(Key::Escape, Modifiers::NONE),
        ],
    );
    assert!(app.active_edit().is_none());

    app.dispatch(UiAction::BeginCellEdit {
        row_id: 1,
        col_idx: 2,
    });
    let _ = run_frame(&ctx, &mut app, size, Vec::new());
    app.active_edit_mut().unwrap().buffer = "99".to_owned();
    let _ = run_frame(
        &ctx,
        &mut app,
        size,
        vec![
            key_press(Key::Enter, Modifiers::NONE),
            key_release(Key::Enter, Modifiers::NONE),
        ],
    );
    assert!(app.active_edit().is_none());
    assert_eq!(app.query_result().rows[0].cells[2], CellValue::Integer(99));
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
fn inline_cell_edit_click_other_cell_toolbar_and_error_focus_retention() {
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

    let row1_name_pos = pos2(709.0, 196.6);
    let row2_qty_pos = pos2(968.0, 228.6);
    let add_row_btn_pos = pos2(355.0, 125.0);

    click_at(&ctx, &mut app, size, row2_qty_pos);
    assert_eq!(app.selected_cell(), Some((2, 2)));
    click_at(&ctx, &mut app, size, row2_qty_pos);
    assert_eq!(
        app.active_edit().map(|e| (e.row_id, e.col_idx)),
        Some((2, 2))
    );

    let _ = run_frame(&ctx, &mut app, size, Vec::new());
    app.active_edit_mut().unwrap().buffer = "77".to_owned();

    click_at(&ctx, &mut app, size, row1_name_pos);
    assert_eq!(app.query_result().rows[1].cells[2], CellValue::Integer(77));
    assert!(app.active_edit().is_none());
    assert_eq!(app.selected_cell(), Some((1, 1)));

    app.dispatch(UiAction::BeginCellEdit {
        row_id: 2,
        col_idx: 2,
    });
    let _ = run_frame(&ctx, &mut app, size, Vec::new());
    app.active_edit_mut().unwrap().buffer = "88".to_owned();

    click_at(&ctx, &mut app, size, row1_name_pos);
    assert_eq!(app.query_result().rows[1].cells[2], CellValue::Integer(88));
    assert_eq!(app.selected_cell(), Some((1, 1)));
    assert!(app.active_edit().is_none());

    click_at(&ctx, &mut app, size, row1_name_pos);
    assert_eq!(
        app.active_edit().map(|e| (e.row_id, e.col_idx)),
        Some((1, 1))
    );

    let _ = run_frame(&ctx, &mut app, size, Vec::new());
    app.active_edit_mut().unwrap().buffer = "Alpha".to_owned();
    click_at(&ctx, &mut app, size, add_row_btn_pos);
    assert_eq!(
        app.query_result().rows[0].cells[1],
        CellValue::Text("Alpha".to_owned())
    );
    assert_eq!(app.query_result().rows.len(), 3);
    assert!(app.active_edit().is_none());

    app.dispatch(UiAction::BeginCellEdit {
        row_id: 2,
        col_idx: 2,
    });
    let _ = run_frame(&ctx, &mut app, size, Vec::new());
    app.active_edit_mut().unwrap().buffer = "not_an_int".to_owned();
    click_at(&ctx, &mut app, size, row1_name_pos);
    assert!(app.active_edit().is_some());
    assert!(app.active_edit().unwrap().error.is_some());
    assert_eq!(app.query_result().rows[1].cells[2], CellValue::Integer(88));

    let _ = run_frame(&ctx, &mut app, size, Vec::new());
    let edit_widget_id = IdbxApp::cell_edit_id().with((2u64, 2usize));
    assert!(ctx.memory(|m| m.has_focus(edit_widget_id)));

    click_at(&ctx, &mut app, size, add_row_btn_pos);
    assert_eq!(app.query_result().rows.len(), 3);
    assert!(app.active_edit().unwrap().error.is_some());

    app.dispatch(UiAction::CancelCellEdit);
    assert!(app.active_edit().is_none());

    app.dispatch(UiAction::BeginCellEdit {
        row_id: 2,
        col_idx: 2,
    });
    app.active_edit_mut().unwrap().buffer = "105".to_owned();
    app.dispatch(UiAction::BeginCellEdit {
        row_id: 1,
        col_idx: 1,
    });
    assert_eq!(app.query_result().rows[1].cells[2], CellValue::Integer(105));
    assert_eq!(
        app.active_edit().map(|e| (e.row_id, e.col_idx)),
        Some((1, 1))
    );
    app.dispatch(UiAction::CancelCellEdit);
    assert!(app.active_edit().is_none());
}

#[test]
fn narrow_1024x680_spacious_modal_and_many_tables_layout() {
    let ctx = Context::default();
    let mut app = IdbxApp::new_headless().unwrap();
    app.skip_startup();
    let narrow = Vec2::new(1024.0, 680.0);

    app.dispatch(UiAction::CycleDensity);
    for idx in 1..=16 {
        {
            let draft = app.table_builder_draft_mut();
            draft.table_name = format!("table_{idx}");
            draft.columns = vec![
                ColumnDraft::new("id", ColumnKind::Integer, false),
                ColumnDraft::new("label", ColumnKind::Text, false),
            ];
        }
        app.dispatch(UiAction::CreateTableFromDraft);
    }
    assert_eq!(app.datasets().len(), 16);

    app.dispatch(UiAction::ToggleAddColumnStrip);
    let narrow_out = run_frame(&ctx, &mut app, narrow, Vec::new());
    assert!(!narrow_out.shapes.is_empty());

    app.dispatch(UiAction::OpenNewTableBuilder);
    {
        let draft = app.table_builder_draft_mut();
        for i in 3..=10 {
            draft
                .columns
                .push(ColumnDraft::new(format!("col_{i}"), ColumnKind::Text, true));
        }
        draft.error = Some("Sample validation error spanning multiple words".to_owned());
    }
    let modal_narrow_out = run_frame(&ctx, &mut app, narrow, Vec::new());
    assert!(!modal_narrow_out.shapes.is_empty());
}

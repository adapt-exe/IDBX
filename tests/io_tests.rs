use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use idbx::data::{
    CellValue, ColumnKind, DataSource, DatasetMeta, QueryPlan, SqliteDataSource,
    export_csv_to_path, export_json_to_path, import_csv_file, import_json_file,
    sanitize_column_names, table_name_from_path, unique_dataset_name,
};
use idbx::error::IdbxError;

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

#[test]
fn identifier_and_dataset_name_sanitization() {
    assert_eq!(table_name_from_path(Path::new("My Sales-2026.csv")), "My_Sales_2026");
    assert_eq!(table_name_from_path(Path::new("2026_report.json")), "t_2026_report");
    assert_eq!(table_name_from_path(Path::new("sqlite_hack.csv")), "t_sqlite_hack");

    let existing = vec![
        DatasetMeta {
            id: "sales".to_owned(),
            display_name: "sales".to_owned(),
            description: String::new(),
            row_count: 0,
        },
        DatasetMeta {
            id: "sales_2".to_owned(),
            display_name: "sales_2".to_owned(),
            description: String::new(),
            row_count: 0,
        },
    ];
    assert_eq!(unique_dataset_name("SALES", &existing), "SALES_3");
    assert_eq!(unique_dataset_name("invoices", &existing), "invoices");

    let cols = sanitize_column_names(&[
        "First Name".to_owned(),
        "First Name".to_owned(),
        "123id".to_owned(),
        "".to_owned(),
        "sqlite_seq".to_owned(),
    ]);
    assert_eq!(
        cols,
        vec![
            "First_Name",
            "First_Name_2",
            "c_123id",
            "col_4",
            "c_sqlite_seq"
        ]
    );
}

#[test]
fn csv_import_type_inference_and_roundtrip_export() {
    let temp = TempDirGuard::new("idbx_io_csv");
    let csv_path = temp.file("q3-expenses.csv");
    fs::write(
        &csv_path,
        "id,created_at,vendor,amount,ratio,approved,note\n\
         1,2026-08-14 08:14:22,Helios,$120.50,0.85,true,Reserved\n\
         2,2026-08-15 09:30:00,Boreal,-$45.00,1.25,false,\n",
    )
    .unwrap();

    let imported = import_csv_file(&csv_path, &[]).unwrap();
    assert_eq!(imported.meta.id, "q3_expenses");
    assert_eq!(imported.schema.columns.len(), 7);
    assert_eq!(imported.schema.columns[0].kind, ColumnKind::Integer);
    assert_eq!(imported.schema.columns[1].kind, ColumnKind::Timestamp);
    assert_eq!(imported.schema.columns[2].kind, ColumnKind::Text);
    assert_eq!(imported.schema.columns[3].kind, ColumnKind::AmountCents);
    assert_eq!(imported.schema.columns[4].kind, ColumnKind::Float);
    assert_eq!(imported.schema.columns[5].kind, ColumnKind::Boolean);
    assert_eq!(imported.schema.columns[6].kind, ColumnKind::Text);
    assert!(imported.schema.columns[6].nullable);
    assert_eq!(imported.rows.len(), 2);
    assert_eq!(imported.rows[0][3], CellValue::AmountCents(12_050));
    assert_eq!(imported.rows[1][3], CellValue::AmountCents(-4_500));
    assert_eq!(imported.rows[1][6], CellValue::Null);

    let mut sqlite = SqliteDataSource::open_in_memory().unwrap();
    sqlite
        .replace_or_import_table(imported.meta, imported.schema, imported.rows)
        .unwrap();
    let result = sqlite.query("q3_expenses", &QueryPlan::default()).unwrap();

    let exported_all = temp.file("exported_all.csv");
    let count_all = export_csv_to_path(&result, &BTreeSet::new(), &exported_all).unwrap();
    assert_eq!(count_all, 2);

    let reimported = import_csv_file(&exported_all, &[]).unwrap();
    assert_eq!(reimported.schema.columns[3].kind, ColumnKind::AmountCents);
    assert_eq!(reimported.rows[0][3], CellValue::AmountCents(12_050));
    assert_eq!(reimported.rows[1][6], CellValue::Null);

    let mut selected = BTreeSet::new();
    selected.insert(result.rows[1].id);
    let exported_sel = temp.file("exported_selected.csv");
    let count_sel = export_csv_to_path(&result, &selected, &exported_sel).unwrap();
    assert_eq!(count_sel, 1);
    let sel_reimported = import_csv_file(&exported_sel, &[]).unwrap();
    assert_eq!(sel_reimported.rows.len(), 1);
    assert_eq!(sel_reimported.rows[0][2], CellValue::Text("Boreal".to_owned()));
}

#[test]
fn json_import_array_and_query_result_and_error_cases() {
    let temp = TempDirGuard::new("idbx_io_json");
    let array_path = temp.file("records.json");
    fs::write(
        &array_path,
        r#"[
            {"id": 10, "name": "Alpha", "amount": "+$500.00", "active": true, "at": "2026-08-14 08:00:00"},
            {"id": 11, "name": "Beta", "amount": "-$12.25", "active": false, "at": "2026-08-14 09:00:00", "tag": "vip"}
        ]"#,
    )
    .unwrap();

    let imported = import_json_file(&array_path, &[]).unwrap();
    assert_eq!(imported.meta.id, "records");
    assert_eq!(imported.rows.len(), 2);
    assert_eq!(imported.schema.column("amount").unwrap().kind, ColumnKind::AmountCents);
    assert_eq!(imported.schema.column("active").unwrap().kind, ColumnKind::Boolean);
    assert_eq!(imported.schema.column("at").unwrap().kind, ColumnKind::Timestamp);
    assert!(imported.schema.column("tag").unwrap().nullable);

    let mut sqlite = SqliteDataSource::open_in_memory().unwrap();
    sqlite
        .replace_or_import_table(imported.meta, imported.schema, imported.rows)
        .unwrap();
    let qr = sqlite.query("records", &QueryPlan::default()).unwrap();

    let json_export = temp.file("exported.json");
    let exported_count = export_json_to_path(&qr, &BTreeSet::new(), &json_export).unwrap();
    assert_eq!(exported_count, 2);

    let qr_reimported = import_json_file(&json_export, &sqlite.list_datasets()).unwrap();
    assert_eq!(qr_reimported.meta.id, "records_2");
    assert_eq!(qr_reimported.rows.len(), 2);
    assert_eq!(
        qr_reimported.schema.column("amount").unwrap().kind,
        ColumnKind::AmountCents
    );

    let empty_csv = temp.file("empty.csv");
    fs::write(&empty_csv, "").unwrap();
    assert!(matches!(
        import_csv_file(&empty_csv, &[]),
        Err(IdbxError::ImportError(_))
    ));

    let bad_json = temp.file("bad.json");
    fs::write(&bad_json, r#"{"not": "an array"}"#).unwrap();
    assert!(matches!(
        import_json_file(&bad_json, &[]),
        Err(IdbxError::ImportError(_))
    ));

    let missing = temp.file("missing.csv");
    assert!(matches!(
        import_csv_file(&missing, &[]),
        Err(IdbxError::FileIo { .. })
    ));
}

#[test]
fn csv_and_json_edge_cases_bom_whitespace_quoted_commas_mixed_and_malformed() {
    let temp = TempDirGuard::new("idbx_io_edge");

    let bom_csv = temp.file("bom_quoted.csv");
    let mut csv_bytes = vec![0xEF, 0xBB, 0xBF];
    csv_bytes.extend_from_slice(
        b"\"full, name\",  score ,amount,note\n\"Doe, Jane\",10,$25.50,\n\"Smith, Bob\",12.5,-$5.00,\"a, b\"\n",
    );
    fs::write(&bom_csv, csv_bytes).unwrap();
    let imported_csv = import_csv_file(&bom_csv, &[]).unwrap();
    assert_eq!(imported_csv.schema.columns[0].name, "full_name");
    assert_eq!(imported_csv.schema.columns[1].name, "score");
    assert_eq!(imported_csv.schema.columns[1].kind, ColumnKind::Float);
    assert_eq!(imported_csv.schema.columns[2].kind, ColumnKind::AmountCents);
    assert_eq!(imported_csv.schema.columns[3].kind, ColumnKind::Text);
    assert!(imported_csv.schema.columns[3].nullable);
    assert_eq!(
        imported_csv.rows[0][0],
        CellValue::Text("Doe, Jane".to_owned())
    );
    assert_eq!(imported_csv.rows[0][1], CellValue::Float(10.0));
    assert_eq!(imported_csv.rows[0][3], CellValue::Null);
    assert_eq!(
        imported_csv.rows[1][3],
        CellValue::Text("a, b".to_owned())
    );

    let bom_only_csv = temp.file("bom_only.csv");
    fs::write(&bom_only_csv, [0xEF, 0xBB, 0xBF]).unwrap();
    assert!(matches!(
        import_csv_file(&bom_only_csv, &[]),
        Err(IdbxError::ImportError(_))
    ));

    let ws_only_csv = temp.file("ws_only.csv");
    fs::write(&ws_only_csv, "   \r\n").unwrap();
    assert!(matches!(
        import_csv_file(&ws_only_csv, &[]),
        Err(IdbxError::ImportError(_))
    ));

    let bom_json = temp.file("bom_mixed.json");
    fs::write(
        &bom_json,
        "\u{FEFF}[{\" val \": 10, \"mix\": 1}, {\" val \": 12.5, \"mix\": \"two\"}]",
    )
    .unwrap();
    let imported_json = import_json_file(&bom_json, &[]).unwrap();
    assert_eq!(imported_json.schema.columns[0].name, "val");
    assert_eq!(imported_json.schema.columns[0].kind, ColumnKind::Float);
    assert_eq!(imported_json.schema.columns[1].kind, ColumnKind::Text);
    assert_eq!(imported_json.rows[0][1], CellValue::Text("1".to_owned()));

    let malformed_json = temp.file("malformed.json");
    fs::write(&malformed_json, "[{\"a\": 1,}]").unwrap();
    assert!(matches!(
        import_json_file(&malformed_json, &[]),
        Err(IdbxError::ImportError(_))
    ));

    let bad_qr_json = temp.file("bad_qr.json");
    fs::write(
        &bad_qr_json,
        r#"{"dataset":"x","columns":[{"name":"n","kind":"Integer","nullable":false,"width_hint":96.0}],"rows":[{"id":1,"cells":[{"Text":"bad"}]}],"total_matching":1,"total_rows":1}"#,
    )
    .unwrap();
    assert!(matches!(
        import_json_file(&bad_qr_json, &[]),
        Err(IdbxError::ImportError(_))
    ));
}

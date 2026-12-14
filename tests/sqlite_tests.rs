use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;

use idbx::data::{
    CellValue, ColumnDef, ColumnKind, DataSource, DatasetMeta, DatasetSchema, InMemoryDataSource,
    QueryParser, QueryPlan, SqliteDataSource, is_valid_timestamp, parse_amount_cents,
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
fn sqlite_persistence_crud_queries_and_summary() {
    let temp = TempDirGuard::new("idbx_sqlite_crud");
    let db_path = temp.file("workspace.db");

    {
        let mut ds = SqliteDataSource::open(&db_path).unwrap();
        assert_eq!(ds.path(), Some(db_path.as_path()));
        assert!(ds.list_datasets().is_empty());

        let cols = vec![
            ColumnDef::new("id", ColumnKind::Integer),
            ColumnDef::new("item", ColumnKind::Text),
            ColumnDef::new("qty", ColumnKind::Integer),
            ColumnDef::new("unit_price", ColumnKind::Float),
            ColumnDef::new("total", ColumnKind::AmountCents),
            ColumnDef::new("paid", ColumnKind::Boolean),
            ColumnDef::new("created_at", ColumnKind::Timestamp),
            ColumnDef::new("notes", ColumnKind::Text).with_nullable(true),
        ];
        ds.create_table("orders", "Customer orders", &cols).unwrap();

        let datasets = ds.list_datasets();
        assert_eq!(datasets.len(), 1);
        assert_eq!(datasets[0].id, "orders");
        assert_eq!(datasets[0].description, "Customer orders");
        assert_eq!(datasets[0].row_count, 0);

        let r1 = ds.insert_row("orders", &[]).unwrap();
        let r2 = ds.insert_row("orders", &[]).unwrap();
        assert_eq!(r1, 1);
        assert_eq!(r2, 2);

        let r3 = ds
            .insert_row(
                "orders",
                &[
                    CellValue::Null,
                    CellValue::Text("Cloud Credit".to_owned()),
                    CellValue::Integer(4),
                    CellValue::Float(12.5),
                    CellValue::AmountCents(50_000),
                    CellValue::Boolean(true),
                    CellValue::Timestamp("2026-08-15 10:00:00".to_owned()),
                    CellValue::Text("Priority".to_owned()),
                ],
            )
            .unwrap();
        assert_eq!(r3, 3);

        ds.update_cell("orders", r1, "item", CellValue::Text("Server Rack".to_owned()))
            .unwrap();
        ds.update_cell("orders", r1, "total", CellValue::AmountCents(-125_050))
            .unwrap();
        ds.update_cell("orders", r2, "item", CellValue::Text("Refund".to_owned()))
            .unwrap();
        ds.update_cell("orders", r2, "total", CellValue::AmountCents(25_000))
            .unwrap();
        ds.update_cell("orders", r2, "paid", CellValue::Boolean(true))
            .unwrap();

        let summary = ds.summary("orders").unwrap();
        assert_eq!(summary.row_count, 3);
        assert_eq!(summary.column_count, 8);
        assert_eq!(summary.positive_amount_sum_cents, 75_000);
        assert_eq!(summary.negative_amount_sum_cents, -125_050);
        assert_eq!(summary.net_amount_cents, -50_050);

        ds.add_column(
            "orders",
            &ColumnDef::new("region", ColumnKind::Text).with_nullable(false),
        )
        .unwrap();
        ds.add_column(
            "orders",
            &ColumnDef::new("audited_at", ColumnKind::Timestamp).with_nullable(false),
        )
        .unwrap();
        ds.update_cell("orders", r1, "region", CellValue::Text("us-east".to_owned()))
            .unwrap();

        let deleted = ds.delete_rows("orders", &[r2]).unwrap();
        assert_eq!(deleted, 1);

        let sql_res = ds
            .query(
                "orders",
                &QueryParser::parse(
                    "SELECT id, item, total FROM orders WHERE paid = true AND total >= $100.00 ORDER BY id DESC LIMIT 1",
                )
                .unwrap(),
            )
            .unwrap();
        assert_eq!(sql_res.total_rows, 2);
        assert_eq!(sql_res.total_matching, 1);
        assert_eq!(sql_res.rows.len(), 1);
        assert_eq!(sql_res.rows[0].cells[1], CellValue::Text("Cloud Credit".to_owned()));

        let like_res = ds
            .query(
                "orders",
                &QueryParser::parse("WHERE item CONTAINS 'rack' OR notes IS NULL").unwrap(),
            )
            .unwrap();
        assert_eq!(like_res.rows.len(), 1);
        assert_eq!(like_res.rows[0].id, r1);

        let ft_res = ds
            .query("orders", &QueryParser::parse("Priority").unwrap())
            .unwrap();
        assert_eq!(ft_res.rows.len(), 1);
        assert_eq!(ft_res.rows[0].id, r3);
    }

    let reopened = SqliteDataSource::open(&db_path).unwrap();
    let datasets = reopened.list_datasets();
    assert_eq!(datasets.len(), 1);
    assert_eq!(datasets[0].id, "orders");
    assert_eq!(datasets[0].row_count, 2);

    let schema = reopened.schema("orders").unwrap();
    assert_eq!(schema.columns.len(), 10);
    assert_eq!(schema.column("total").unwrap().kind, ColumnKind::AmountCents);
    assert_eq!(schema.column("paid").unwrap().kind, ColumnKind::Boolean);
    assert_eq!(schema.column("audited_at").unwrap().kind, ColumnKind::Timestamp);

    let all = reopened.query("orders", &QueryPlan::default()).unwrap();
    assert_eq!(all.rows.len(), 2);
    assert_eq!(all.rows[0].cells[1], CellValue::Text("Server Rack".to_owned()));
}

#[test]
fn sqlite_identifier_and_type_validation_and_replace_table() {
    let mut ds = SqliteDataSource::open_in_memory().unwrap();
    assert!(ds.path().is_none());

    for bad in ["", "123abc", "bad-name", "sqlite_master", "_idbx_meta_test"] {
        let err = ds
            .create_table(bad, "", &[ColumnDef::new("id", ColumnKind::Integer)])
            .unwrap_err();
        assert!(matches!(err, IdbxError::InvalidIdentifier { .. }));
    }

    ds.create_table("items", "Items", &[ColumnDef::new("id", ColumnKind::Integer)])
        .unwrap();

    let dup_tbl = ds
        .create_table("ITEMS", "", &[ColumnDef::new("id", ColumnKind::Integer)])
        .unwrap_err();
    assert!(matches!(dup_tbl, IdbxError::DatasetAlreadyExists(_)));

    let dup_col = ds
        .add_column("items", &ColumnDef::new("ID", ColumnKind::Text))
        .unwrap_err();
    assert!(matches!(dup_col, IdbxError::ColumnAlreadyExists { .. }));

    let row_id = ds.insert_row("items", &[CellValue::Integer(10)]).unwrap();
    let bad_cell = ds
        .update_cell("items", row_id, "id", CellValue::Text("wrong".to_owned()))
        .unwrap_err();
    assert!(matches!(bad_cell, IdbxError::TypeMismatch { .. }));

    let bad_row = ds
        .update_cell("items", 999, "id", CellValue::Integer(1))
        .unwrap_err();
    assert!(matches!(bad_row, IdbxError::UnknownRow { .. }));

    let meta = DatasetMeta {
        id: "items".to_owned(),
        display_name: "items".to_owned(),
        description: "Replaced".to_owned(),
        row_count: 0,
    };
    let schema = DatasetSchema {
        dataset: "items".to_owned(),
        columns: vec![
            ColumnDef::new("id", ColumnKind::Integer),
            ColumnDef::new("label", ColumnKind::Text),
        ],
    };
    ds.replace_or_import_table(
        meta,
        schema,
        vec![vec![
            CellValue::Integer(42),
            CellValue::Text("Forty Two".to_owned()),
        ]],
    )
    .unwrap();
    let res = ds.query("items", &QueryPlan::default()).unwrap();
    assert_eq!(res.rows.len(), 1);
    assert_eq!(res.rows[0].cells[1], CellValue::Text("Forty Two".to_owned()));
}

#[test]
fn external_sqlite_inspection_and_without_rowid_fallback() {
    let temp = TempDirGuard::new("idbx_external_db");
    let missing = temp.file("does_not_exist.db");
    let err = SqliteDataSource::open_external(&missing).err().unwrap();
    assert!(matches!(err, IdbxError::FileIo { .. }));

    let ext_path = temp.file("external.sqlite");
    {
        let conn = rusqlite::Connection::open(&ext_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE products (
                id INTEGER PRIMARY KEY,
                sku TEXT NOT NULL,
                price REAL NOT NULL,
                active BOOLEAN NOT NULL,
                updated_at TIMESTAMP
            );
            INSERT INTO products (id, sku, price, active, updated_at) VALUES
                (1, 'SKU-A', 19.99, 1, '2026-08-01 12:00:00'),
                (2, 'SKU-B', 5.50, 0, NULL);
            CREATE TABLE kv_store (
                k TEXT PRIMARY KEY,
                v TEXT NOT NULL
            ) WITHOUT ROWID;
            INSERT INTO kv_store (k, v) VALUES ('alpha', 'one'), ('beta', 'two');",
        )
        .unwrap();
    }

    let mut ext = SqliteDataSource::open_external(&ext_path).unwrap();
    let list = ext.list_datasets();
    let names: Vec<&str> = list.iter().map(|d| d.id.as_str()).collect();
    assert_eq!(names, vec!["products", "kv_store"]);

    let prod_schema = ext.schema("products").unwrap();
    assert_eq!(prod_schema.column("id").unwrap().kind, ColumnKind::Integer);
    assert_eq!(prod_schema.column("sku").unwrap().kind, ColumnKind::Text);
    assert_eq!(prod_schema.column("price").unwrap().kind, ColumnKind::Float);
    assert_eq!(prod_schema.column("active").unwrap().kind, ColumnKind::Boolean);
    assert_eq!(
        prod_schema.column("updated_at").unwrap().kind,
        ColumnKind::Timestamp
    );

    let prod_res = ext
        .query("products", &QueryParser::parse("WHERE active = true").unwrap())
        .unwrap();
    assert_eq!(prod_res.rows.len(), 1);
    assert_eq!(prod_res.rows[0].cells[1], CellValue::Text("SKU-A".to_owned()));

    let kv_res = ext.query("kv_store", &QueryPlan::default()).unwrap();
    assert_eq!(kv_res.rows.len(), 2);
    assert_eq!(kv_res.rows[0].id, 1);
    assert_eq!(kv_res.rows[1].id, 2);

    let edit_err = ext
        .update_cell("kv_store", 1, "v", CellValue::Text("changed".to_owned()))
        .unwrap_err();
    assert!(matches!(edit_err, IdbxError::UnsupportedOperation(_)));
}

#[test]
fn in_memory_crud_parity_and_model_parsing_helpers() {
    assert_eq!(parse_amount_cents("+$10,000.00"), Some(1_000_000));
    assert_eq!(parse_amount_cents("-$5.99"), Some(-599));
    assert_eq!(parse_amount_cents("$-5.99"), Some(-599));
    assert_eq!(parse_amount_cents("12.345"), None);
    assert_eq!(parse_amount_cents(""), None);

    assert!(is_valid_timestamp("2026-08-14 08:14:22"));
    assert!(is_valid_timestamp("2024-02-29T23:59:59"));
    assert!(!is_valid_timestamp("2025-02-29 12:00:00"));
    assert!(!is_valid_timestamp("2026-13-01 00:00:00"));
    assert!(!is_valid_timestamp("not-a-timestamp"));

    assert_eq!(ColumnKind::from_meta_str("amount"), Some(ColumnKind::AmountCents));
    assert_eq!(ColumnKind::from_meta_str("unknown"), None);
    assert_eq!(ColumnKind::ALL.len(), 6);

    let amt_col = ColumnDef::new("amount", ColumnKind::AmountCents);
    let parsed_amt = CellValue::parse_for_column(&amt_col, "-$42.50").unwrap();
    assert_eq!(parsed_amt, CellValue::AmountCents(-4250));
    assert_eq!(parsed_amt.format_edit_string(), "-42.50");
    assert_eq!(parsed_amt.format_csv_string(), "-$42.50");

    let null_col = ColumnDef::new("note", ColumnKind::Text).with_nullable(true);
    assert_eq!(CellValue::parse_for_column(&null_col, "").unwrap(), CellValue::Null);
    assert_eq!(CellValue::Null.format_edit_string(), "");
    assert_eq!(CellValue::Null.format_csv_string(), "");

    let ts_col = ColumnDef::new("ts", ColumnKind::Timestamp);
    let default_ts = CellValue::default_for_column(&ts_col);
    assert!(is_valid_timestamp(&default_ts.format_display()));

    let mut mem = InMemoryDataSource::new_empty();
    mem.create_table(
        "ledger",
        "In-memory ledger",
        &[
            ColumnDef::new("id", ColumnKind::Integer),
            ColumnDef::new("amount", ColumnKind::AmountCents),
        ],
    )
    .unwrap();
    let r1 = mem.insert_row("ledger", &[]).unwrap();
    mem.update_cell("ledger", r1, "amount", CellValue::AmountCents(2500))
        .unwrap();
    mem.add_column(
        "ledger",
        &ColumnDef::new("memo", ColumnKind::Text).with_nullable(true),
    )
    .unwrap();
    assert_eq!(mem.summary("ledger").unwrap().net_amount_cents, 2500);
    assert_eq!(mem.delete_rows("ledger", &[r1]).unwrap(), 1);
}

#[test]
fn sqlite_composite_pk_rowid_column_shadowing_and_external_currency_summary() {
    let temp = TempDirGuard::new("idbx_sqlite_edge");
    let ext_path = temp.file("edge.sqlite");
    {
        let conn = rusqlite::Connection::open(&ext_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE pairs (
                a INTEGER NOT NULL,
                b INTEGER NOT NULL,
                label TEXT NOT NULL,
                PRIMARY KEY (a, b)
            );
            CREATE TABLE shadowed (
                rowid TEXT NOT NULL,
                val INTEGER NOT NULL
            );
            INSERT INTO shadowed (rowid, val) VALUES ('r1', 10), ('r2', 20);
            CREATE TABLE payouts (
                id INTEGER PRIMARY KEY,
                amt CURRENCY NOT NULL
            );
            INSERT INTO payouts (id, amt) VALUES (1, 12.5), (2, '-$4.00');",
        )
        .unwrap();
    }

    let mut ext = SqliteDataSource::open_external(&ext_path).unwrap();

    let pairs_schema = ext.schema("pairs").unwrap();
    assert!(!pairs_schema.column("a").unwrap().nullable);
    let inserted = ext
        .insert_row(
            "pairs",
            &[
                CellValue::Integer(1),
                CellValue::Integer(2),
                CellValue::Text("first".to_owned()),
            ],
        )
        .unwrap();
    assert!(inserted >= 1);

    let sh_res = ext.query("shadowed", &QueryPlan::default()).unwrap();
    assert_eq!(sh_res.rows.len(), 2);
    assert_eq!(sh_res.rows[0].id, 1);
    assert_eq!(sh_res.rows[0].cells[0], CellValue::Text("r1".to_owned()));
    ext.update_cell("shadowed", 1, "val", CellValue::Integer(99))
        .unwrap();
    let deleted = ext.delete_rows("shadowed", &[2]).unwrap();
    assert_eq!(deleted, 1);
    let sh_after = ext.query("shadowed", &QueryPlan::default()).unwrap();
    assert_eq!(sh_after.rows.len(), 1);
    assert_eq!(sh_after.rows[0].cells[1], CellValue::Integer(99));

    let pay_summary = ext.summary("payouts").unwrap();
    assert_eq!(pay_summary.positive_amount_sum_cents, 1250);
    assert_eq!(pay_summary.negative_amount_sum_cents, -400);
    assert_eq!(pay_summary.net_amount_cents, 850);
}

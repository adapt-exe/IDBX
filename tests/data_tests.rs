use std::cmp::Ordering;

use idbx::data::{
    CellValue, ColumnDef, ColumnKind, CompareOp, DataRow, DataSource, DatasetMeta, DatasetSchema,
    FilterLiteral, InMemoryDataSource, LogicalOp, Predicate, QueryParser, QueryPlan,
    SortDirection,
};
use idbx::error::IdbxError;

#[test]
fn parse_empty_and_whitespace_returns_default_plan() {
    assert_eq!(QueryParser::parse("").unwrap(), QueryPlan::default());
    assert_eq!(
        QueryParser::parse("   \t\n  ").unwrap(),
        QueryPlan::default()
    );
}

#[test]
fn parse_free_text_mode_for_non_sql_queries() {
    let plan = QueryParser::parse("  Cloud Infra  ").unwrap();
    assert_eq!(plan.free_text.as_deref(), Some("Cloud Infra"));
    assert!(plan.filter.is_none());

    let orders = QueryParser::parse("orders").unwrap();
    assert_eq!(orders.free_text.as_deref(), Some("orders"));

    let selected = QueryParser::parse("selected rows").unwrap();
    assert_eq!(selected.free_text.as_deref(), Some("selected rows"));

    let from_word = QueryParser::parse("fromage").unwrap();
    assert_eq!(from_word.free_text.as_deref(), Some("fromage"));
}

#[test]
fn parse_full_sql_clauses_case_insensitive() {
    let plan = QueryParser::parse(
        "select id, counterparty, amount from transactions where cleared = true order by amount desc limit 5;",
    )
    .unwrap();

    assert_eq!(plan.dataset.as_deref(), Some("transactions"));
    assert_eq!(
        plan.select_columns,
        Some(vec![
            "id".to_owned(),
            "counterparty".to_owned(),
            "amount".to_owned()
        ])
    );
    assert_eq!(
        plan.filter,
        Some(Predicate::Comparison {
            column: "cleared".to_owned(),
            op: CompareOp::Eq,
            value: FilterLiteral::Boolean(true),
        })
    );
    assert_eq!(
        plan.sort.as_ref().map(|s| (&s.column, s.direction)),
        Some((&"amount".to_owned(), SortDirection::Desc))
    );
    assert_eq!(plan.limit, Some(5));
    assert!(plan.free_text.is_none());
}

#[test]
fn parse_partial_sql_entry_points() {
    let from_only = QueryParser::parse("FROM accounts").unwrap();
    assert_eq!(from_only.dataset.as_deref(), Some("accounts"));
    assert!(from_only.select_columns.is_none());

    let where_only = QueryParser::parse("WHERE amount >= +100").unwrap();
    assert_eq!(
        where_only.filter,
        Some(Predicate::Comparison {
            column: "amount".to_owned(),
            op: CompareOp::Gte,
            value: FilterLiteral::Number {
                raw: "+100".to_owned(),
                has_currency: false,
            },
        })
    );

    let order_only = QueryParser::parse("ORDER BY id").unwrap();
    assert_eq!(
        order_only.sort.as_ref().map(|s| s.direction),
        Some(SortDirection::Asc)
    );

    let limit_only = QueryParser::parse("LIMIT 12").unwrap();
    assert_eq!(limit_only.limit, Some(12));
}

#[test]
fn parse_precedence_and_parentheses() {
    let without_parens = QueryParser::parse(
        "WHERE category = 'Cloud Infra' OR category = 'Payroll' AND amount < -500",
    )
    .unwrap();

    match without_parens.filter.unwrap() {
        Predicate::Binary {
            left,
            op: LogicalOp::Or,
            right,
        } => {
            assert!(matches!(*left, Predicate::Comparison { .. }));
            assert!(matches!(
                *right,
                Predicate::Binary {
                    op: LogicalOp::And,
                    ..
                }
            ));
        }
        other => panic!("unexpected predicate structure: {other:?}"),
    }

    let with_parens = QueryParser::parse(
        "WHERE (category = 'Cloud Infra' OR category = 'Payroll') AND amount < -500",
    )
    .unwrap();

    match with_parens.filter.unwrap() {
        Predicate::Binary {
            left,
            op: LogicalOp::And,
            right,
        } => {
            assert!(matches!(
                *left,
                Predicate::Binary {
                    op: LogicalOp::Or,
                    ..
                }
            ));
            assert!(matches!(*right, Predicate::Comparison { .. }));
        }
        other => panic!("unexpected predicate structure: {other:?}"),
    }
}

#[test]
fn parse_signed_currency_and_operators() {
    let plan = QueryParser::parse(
        "WHERE amount >= -$5.99 AND amount <= +$10,000.00 AND category <> 'Tax' AND note IS NOT NULL",
    )
    .unwrap();
    assert!(plan.filter.is_some());

    let ne_plan = QueryParser::parse("WHERE account != \"Cloud Treasury\"").unwrap();
    assert_eq!(
        ne_plan.filter,
        Some(Predicate::Comparison {
            column: "account".to_owned(),
            op: CompareOp::Ne,
            value: FilterLiteral::Text("Cloud Treasury".to_owned()),
        })
    );
}

#[test]
fn parse_syntax_errors_report_byte_positions() {
    let cases = [
        ("SELECT", 6usize),
        ("SELECT * FROM", 13usize),
        ("SELECT id, FROM transactions", 11usize),
        ("WHERE (amount > 0", 17usize),
        ("WHERE counterparty = 'unterminated", 21usize),
        ("WHERE amount > 10.2.3", 19usize),
        ("ORDER amount DESC", 6usize),
        ("LIMIT -5", 6usize),
        ("LIMIT 1.5", 6usize),
        ("LIMIT abc", 6usize),
        ("WHERE amount = 10 EXTRA", 18usize),
        ("WHERE ! amount = 1", 6usize),
        ("WHERE amount =", 14usize),
    ];

    for (sql, expected_pos) in cases {
        let err = QueryParser::parse(sql).unwrap_err();
        match err {
            IdbxError::QueryParse { position, .. } => {
                assert_eq!(position, expected_pos, "unexpected position for `{sql}`");
            }
            other => panic!("expected QueryParse for `{sql}`, got {other:?}"),
        }
    }
}

#[test]
fn cell_value_formatting_sign_and_typed_cmp() {
    assert_eq!(
        CellValue::AmountCents(1_000_000).format_display(),
        "+$10,000.00"
    );
    assert_eq!(CellValue::AmountCents(-599).format_display(), "-$5.99");
    assert_eq!(CellValue::AmountCents(0).format_display(), "$0.00");
    assert_eq!(
        CellValue::AmountCents(i64::MIN).format_display(),
        "-$92,233,720,368,547,758.08"
    );

    assert_eq!(
        CellValue::AmountCents(100).is_positive_amount(),
        Some(true)
    );
    assert_eq!(
        CellValue::AmountCents(-1).is_positive_amount(),
        Some(false)
    );
    assert_eq!(CellValue::AmountCents(0).is_positive_amount(), None);
    assert_eq!(CellValue::Integer(10).is_positive_amount(), None);

    assert_eq!(
        CellValue::Integer(-20).cmp_typed(&CellValue::Integer(5)),
        Ordering::Less
    );
    assert_eq!(
        CellValue::AmountCents(-599).cmp_typed(&CellValue::AmountCents(1000)),
        Ordering::Less
    );
    assert_eq!(
        CellValue::Float(-1.5).cmp_typed(&CellValue::Float(2.5)),
        Ordering::Less
    );
    assert_eq!(
        CellValue::Boolean(false).cmp_typed(&CellValue::Boolean(true)),
        Ordering::Less
    );
    assert_eq!(
        CellValue::Null.cmp_typed(&CellValue::Integer(-999)),
        Ordering::Less
    );
    assert_eq!(
        CellValue::Null.cmp_typed(&CellValue::Null),
        Ordering::Equal
    );
}

#[test]
fn sort_direction_toggle_cycle_behavior() {
    assert_eq!(SortDirection::toggle_cycle(None), Some(SortDirection::Asc));
    assert_eq!(
        SortDirection::toggle_cycle(Some(SortDirection::Asc)),
        Some(SortDirection::Desc)
    );
    assert_eq!(
        SortDirection::toggle_cycle(Some(SortDirection::Desc)),
        None
    );
    assert_eq!(SortDirection::Asc.toggle(), SortDirection::Desc);
    assert_eq!(SortDirection::Desc.toggle(), SortDirection::Asc);
}

#[test]
fn seeded_datasource_supports_queries_operators_sorting_and_summaries() {
    let ds = InMemoryDataSource::seeded_default();
    let datasets = ds.list_datasets();
    let ids: Vec<&str> = datasets.iter().map(|d| d.id.as_str()).collect();
    assert_eq!(ids, vec!["transactions", "accounts", "queries"]);

    let summary = ds.summary("transactions").unwrap();
    assert_eq!(summary.row_count, 18);
    assert_eq!(summary.column_count, 8);
    assert!(summary.positive_amount_sum_cents > 0);
    assert!(summary.negative_amount_sum_cents < 0);
    assert_eq!(
        summary.net_amount_cents,
        summary.positive_amount_sum_cents + summary.negative_amount_sum_cents
    );

    let like_plan =
        QueryParser::parse("SELECT id, counterparty FROM transactions WHERE counterparty LIKE '%cloud%'")
            .unwrap();
    let like_res = ds.query("transactions", &like_plan).unwrap();
    assert_eq!(like_res.columns.len(), 2);
    assert_eq!(like_res.rows.len(), 1);
    assert_eq!(
        like_res.rows[0].cells[1],
        CellValue::Text("Helios Cloud Compute".to_owned())
    );

    let wildcard_plan =
        QueryParser::parse("WHERE code LIKE 'ACC-100_' ORDER BY id DESC LIMIT 3").unwrap();
    let wildcard_res = ds.query("accounts", &wildcard_plan).unwrap();
    assert_eq!(wildcard_res.total_matching, 8);
    assert_eq!(wildcard_res.total_rows, 8);
    assert_eq!(wildcard_res.rows.len(), 3);
    assert_eq!(wildcard_res.rows[0].cells[0], CellValue::Integer(8));

    let contains_plan =
        QueryParser::parse("WHERE category CONTAINS 'invoice' AND amount >= +10000").unwrap();
    let contains_res = ds.query("transactions", &contains_plan).unwrap();
    assert_eq!(contains_res.rows.len(), 2);

    let neg_amount_plan =
        QueryParser::parse("WHERE amount >= -6 AND amount < 0").unwrap();
    let neg_amount_res = ds.query("transactions", &neg_amount_plan).unwrap();
    assert_eq!(neg_amount_res.rows.len(), 1);
    assert_eq!(neg_amount_res.rows[0].cells[5], CellValue::AmountCents(-599));

    let null_plan = QueryParser::parse("WHERE note IS NULL").unwrap();
    let null_res = ds.query("transactions", &null_plan).unwrap();
    assert_eq!(null_res.rows.len(), 4);

    let parens_plan = QueryParser::parse(
        "WHERE (category = 'Cloud Infra' OR category = 'Payroll') AND cleared = false",
    )
    .unwrap();
    let parens_res = ds.query("transactions", &parens_plan).unwrap();
    assert_eq!(parens_res.rows.len(), 1);
    assert_eq!(parens_res.rows[0].cells[0], CellValue::Integer(1007));

    let free_text_plan = QueryParser::parse("Helios").unwrap();
    let free_text_res = ds.query("transactions", &free_text_plan).unwrap();
    assert_eq!(free_text_res.rows.len(), 1);
}

#[test]
fn custom_empty_and_insert_dataset() {
    let mut ds = InMemoryDataSource::new_empty();
    assert!(ds.list_datasets().is_empty());

    let schema = DatasetSchema {
        dataset: "metrics".to_owned(),
        columns: vec![
            ColumnDef::new("id", ColumnKind::Integer),
            ColumnDef::new("score", ColumnKind::Float),
        ],
    };
    let rows = vec![
        DataRow {
            id: 1,
            cells: vec![CellValue::Integer(1), CellValue::Float(98.5)],
        },
        DataRow {
            id: 2,
            cells: vec![CellValue::Integer(2), CellValue::Float(42.0)],
        },
    ];
    let meta = DatasetMeta {
        id: "metrics".to_owned(),
        display_name: "Metrics".to_owned(),
        description: "Test metrics".to_owned(),
        row_count: 0,
    };

    ds.insert_dataset(meta, schema, rows).unwrap();
    let plan = QueryParser::parse("WHERE score > 50 ORDER BY score DESC").unwrap();
    let res = ds.query("metrics", &plan).unwrap();
    assert_eq!(res.rows.len(), 1);
    assert_eq!(res.rows[0].id, 1);
}

#[test]
fn datasource_validates_unknown_dataset_column_and_type_mismatches() {
    let ds = InMemoryDataSource::seeded_default();

    let missing_ds = ds.schema("missing_table").unwrap_err();
    assert!(matches!(missing_ds, IdbxError::UnknownDataset(_)));

    let from_missing =
        ds.query("transactions", &QueryParser::parse("FROM nonexistent").unwrap())
            .unwrap_err();
    assert!(matches!(from_missing, IdbxError::UnknownDataset(_)));

    let bad_select = ds
        .query("transactions", &QueryParser::parse("SELECT nope").unwrap())
        .unwrap_err();
    assert!(matches!(bad_select, IdbxError::UnknownColumn { .. }));

    let bad_where = ds
        .query(
            "transactions",
            &QueryParser::parse("WHERE nope = 1").unwrap(),
        )
        .unwrap_err();
    assert!(matches!(bad_where, IdbxError::UnknownColumn { .. }));

    let bad_order = ds
        .query(
            "transactions",
            &QueryParser::parse("ORDER BY nope DESC").unwrap(),
        )
        .unwrap_err();
    assert!(matches!(bad_order, IdbxError::UnknownColumn { .. }));

    let mismatch_cases = [
        "WHERE id = 'not_int'",
        "WHERE id = 1.5",
        "WHERE id = $10",
        "WHERE amount = 'not_money'",
        "WHERE amount = 12.345",
        "WHERE cleared = 1",
        "WHERE cleared > true",
        "WHERE id LIKE '%1%'",
        "WHERE account CONTAINS 42",
        "WHERE note > NULL",
    ];

    for sql in mismatch_cases {
        let plan = QueryParser::parse(sql).unwrap();
        let err = ds.query("transactions", &plan).unwrap_err();
        assert!(
            matches!(err, IdbxError::TypeMismatch { .. }),
            "expected TypeMismatch for `{sql}`, got {err:?}"
        );
    }

    let float_mismatch = ds
        .query(
            "queries",
            &QueryParser::parse("WHERE duration_ms = 'fast'").unwrap(),
        )
        .unwrap_err();
    assert!(matches!(float_mismatch, IdbxError::TypeMismatch { .. }));
}

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use crate::data::model::{
    CellValue, ColumnDef, ColumnKind, CompareOp, DataRow, DataSource, DatasetMeta, DatasetSchema,
    DatasetSummary, FilterLiteral, LogicalOp, Predicate, QueryPlan, QueryResult, SortDirection,
    parse_amount_cents, validate_sql_identifier,
};
use crate::error::IdbxError;

#[derive(Debug, Clone)]
struct StoredDataset {
    meta: DatasetMeta,
    schema: DatasetSchema,
    rows: Vec<DataRow>,
}

#[derive(Debug, Clone, Default)]
pub struct InMemoryDataSource {
    datasets: Vec<StoredDataset>,
    index: HashMap<String, usize>,
}

impl InMemoryDataSource {
    pub fn new_empty() -> Self {
        Self::default()
    }

    pub fn insert_dataset(
        &mut self,
        mut meta: DatasetMeta,
        schema: DatasetSchema,
        rows: Vec<DataRow>,
    ) -> Result<(), IdbxError> {
        if meta.id != schema.dataset {
            return Err(IdbxError::ThemeValidation {
                field: "dataset".to_owned(),
                message: format!(
                    "dataset id '{}' does not match schema dataset '{}'",
                    meta.id, schema.dataset
                ),
            });
        }

        for row in &rows {
            validate_row_cells(&schema, &row.cells)?;
        }

        meta.row_count = rows.len();
        let key = meta.id.to_ascii_lowercase();
        let stored = StoredDataset { meta, schema, rows };
        if let Some(&idx) = self.index.get(&key) {
            self.datasets[idx] = stored;
        } else {
            let idx = self.datasets.len();
            self.datasets.push(stored);
            self.index.insert(key, idx);
        }
        Ok(())
    }

    pub fn seeded_default() -> Self {
        let mut source = Self::new_empty();
        let _ = source.seed_transactions();
        let _ = source.seed_accounts();
        let _ = source.seed_queries();
        source
    }

    fn find_dataset(&self, dataset: &str) -> Result<&StoredDataset, IdbxError> {
        let key = dataset.to_ascii_lowercase();
        let Some(&idx) = self.index.get(&key) else {
            return Err(IdbxError::UnknownDataset(dataset.to_owned()));
        };
        self.datasets
            .get(idx)
            .ok_or_else(|| IdbxError::UnknownDataset(dataset.to_owned()))
    }

    fn find_dataset_mut(&mut self, dataset: &str) -> Result<&mut StoredDataset, IdbxError> {
        let key = dataset.to_ascii_lowercase();
        let Some(&idx) = self.index.get(&key) else {
            return Err(IdbxError::UnknownDataset(dataset.to_owned()));
        };
        self.datasets
            .get_mut(idx)
            .ok_or_else(|| IdbxError::UnknownDataset(dataset.to_owned()))
    }

    fn seed_transactions(&mut self) -> Result<(), IdbxError> {
        let schema = DatasetSchema {
            dataset: "transactions".to_owned(),
            columns: vec![
                ColumnDef::new("id", ColumnKind::Integer).with_width_hint(72.0),
                ColumnDef::new("timestamp", ColumnKind::Timestamp).with_width_hint(168.0),
                ColumnDef::new("account", ColumnKind::Text).with_width_hint(160.0),
                ColumnDef::new("counterparty", ColumnKind::Text).with_width_hint(200.0),
                ColumnDef::new("category", ColumnKind::Text).with_width_hint(148.0),
                ColumnDef::new("amount", ColumnKind::AmountCents).with_width_hint(136.0),
                ColumnDef::new("cleared", ColumnKind::Boolean).with_width_hint(84.0),
                ColumnDef::new("note", ColumnKind::Text)
                    .with_nullable(true)
                    .with_width_hint(210.0),
            ],
        };

        type TxSeedRow<'a> = (u64, &'a str, &'a str, &'a str, &'a str, i64, bool, Option<&'a str>);
        let raw_rows: Vec<TxSeedRow<'_>> = vec![
            (
                1001,
                "2026-08-14 08:14:22",
                "Operating Checking",
                "Vertex SaaS Billing",
                "SaaS Revenue",
                4_820_000,
                true,
                Some("Enterprise annual cohort batch"),
            ),
            (
                1002,
                "2026-08-14 09:05:11",
                "Cloud Treasury",
                "Helios Cloud Compute",
                "Cloud Infra",
                -384_025,
                true,
                Some("GPU cluster reserved capacity"),
            ),
            (
                1003,
                "2026-08-14 10:32:49",
                "Payroll Reserve",
                "Northstar Payroll",
                "Payroll",
                -1_940_000,
                true,
                Some("Mid-month engineering disbursement"),
            ),
            (
                1004,
                "2026-08-14 11:18:03",
                "API Settlement",
                "Meridian Telemetry",
                "API Usage",
                128_450,
                true,
                None,
            ),
            (
                1005,
                "2026-08-14 12:47:19",
                "Operating Checking",
                "Cascade Data Transit",
                "Cloud Infra",
                -46_290,
                true,
                Some("Cross-region egress settlement"),
            ),
            (
                1006,
                "2026-08-14 13:55:41",
                "API Settlement",
                "Summit Invoice #4082",
                "Invoice Settlement",
                1_000_000,
                true,
                Some("Q3 platform milestone"),
            ),
            (
                1007,
                "2026-08-14 14:21:08",
                "Operating Checking",
                "Aperture CI Runners",
                "Cloud Infra",
                -599,
                false,
                Some("On-demand burst runner fee"),
            ),
            (
                1008,
                "2026-08-14 15:09:30",
                "Cloud Treasury",
                "Cobalt Object Storage",
                "Cloud Infra",
                -112_840,
                true,
                None,
            ),
            (
                1009,
                "2026-08-14 16:40:12",
                "API Settlement",
                "Beacon Analytics Corp",
                "SaaS Revenue",
                645_000,
                true,
                Some("Tier-3 metered API overage"),
            ),
            (
                1010,
                "2026-08-15 08:02:55",
                "Operating Checking",
                "Keystone Tax Escrow",
                "Tax Escrow",
                -520_000,
                true,
                Some("Federal quarterly withholding"),
            ),
            (
                1011,
                "2026-08-15 09:44:17",
                "R&D Hardware Budget",
                "Ironwood Workstation Co",
                "Hardware Lease",
                -285_500,
                false,
                Some("Build farm rack allocation"),
            ),
            (
                1012,
                "2026-08-15 11:12:04",
                "API Settlement",
                "Orbit Payments Clearing",
                "Invoice Settlement",
                892_300,
                true,
                None,
            ),
            (
                1013,
                "2026-08-15 13:28:46",
                "Operating Checking",
                "Stratus DNS Edge",
                "Cloud Infra",
                -18_450,
                true,
                Some("Anycast edge routing tier"),
            ),
            (
                1014,
                "2026-08-15 15:19:23",
                "Cloud Treasury",
                "Atlas Observability",
                "API Usage",
                -74_200,
                true,
                Some("Log ingestion volume pack"),
            ),
            (
                1015,
                "2026-08-15 16:51:09",
                "API Settlement",
                "Harbor Logistics Group",
                "SaaS Revenue",
                315_000,
                false,
                Some("Pending ACH confirmation"),
            ),
            (
                1016,
                "2026-08-16 09:15:33",
                "Operating Checking",
                "Boreal Mail Relay",
                "API Usage",
                -9_475,
                true,
                None,
            ),
            (
                1017,
                "2026-08-16 10:48:51",
                "Payroll Reserve",
                "Northstar Benefits",
                "Payroll",
                -312_000,
                true,
                Some("Monthly health and 401k transfer"),
            ),
            (
                1018,
                "2026-08-16 12:05:14",
                "API Settlement",
                "Granite Financial Systems",
                "Invoice Settlement",
                1_540_000,
                true,
                Some("Annual API SLA renewal"),
            ),
        ];

        let rows = raw_rows
            .into_iter()
            .map(
                |(id, ts, account, counterparty, category, amount, cleared, note)| DataRow {
                    id,
                    cells: vec![
                        CellValue::Integer(id as i64),
                        CellValue::Timestamp(ts.to_owned()),
                        CellValue::Text(account.to_owned()),
                        CellValue::Text(counterparty.to_owned()),
                        CellValue::Text(category.to_owned()),
                        CellValue::AmountCents(amount),
                        CellValue::Boolean(cleared),
                        match note {
                            Some(text) => CellValue::Text(text.to_owned()),
                            None => CellValue::Null,
                        },
                    ],
                },
            )
            .collect();

        let meta = DatasetMeta {
            id: "transactions".to_owned(),
            display_name: "transactions".to_owned(),
            description: "Signed cashflow ledger for infra, payroll, SaaS billing, and invoices"
                .to_owned(),
            row_count: 0,
        };

        self.insert_dataset(meta, schema, rows)
    }

    fn seed_accounts(&mut self) -> Result<(), IdbxError> {
        let schema = DatasetSchema {
            dataset: "accounts".to_owned(),
            columns: vec![
                ColumnDef::new("id", ColumnKind::Integer).with_width_hint(72.0),
                ColumnDef::new("code", ColumnKind::Text).with_width_hint(110.0),
                ColumnDef::new("name", ColumnKind::Text).with_width_hint(190.0),
                ColumnDef::new("kind", ColumnKind::Text).with_width_hint(120.0),
                ColumnDef::new("currency", ColumnKind::Text).with_width_hint(88.0),
                ColumnDef::new("balance", ColumnKind::AmountCents).with_width_hint(144.0),
                ColumnDef::new("monthly_delta", ColumnKind::AmountCents).with_width_hint(144.0),
                ColumnDef::new("active", ColumnKind::Boolean).with_width_hint(80.0),
                ColumnDef::new("updated_at", ColumnKind::Timestamp).with_width_hint(168.0),
            ],
        };

        type AccountSeedRow<'a> = (u64, &'a str, &'a str, &'a str, &'a str, i64, i64, bool, &'a str);
        let raw_rows: Vec<AccountSeedRow<'_>> = vec![
            (
                1,
                "ACC-1001",
                "Operating Checking",
                "Checking",
                "USD",
                18_425_000,
                2_140_500,
                true,
                "2026-08-16 09:15:33",
            ),
            (
                2,
                "ACC-1002",
                "Cloud Treasury",
                "Treasury",
                "USD",
                9_241_050,
                -571_065,
                true,
                "2026-08-15 15:19:23",
            ),
            (
                3,
                "ACC-1003",
                "Payroll Reserve",
                "Reserve",
                "USD",
                6_480_000,
                -2_252_000,
                true,
                "2026-08-16 10:48:51",
            ),
            (
                4,
                "ACC-1004",
                "API Settlement",
                "Clearing",
                "USD",
                4_912_300,
                3_520_750,
                true,
                "2026-08-16 12:05:14",
            ),
            (
                5,
                "ACC-1005",
                "R&D Hardware Budget",
                "Budget",
                "USD",
                1_150_000,
                -285_500,
                true,
                "2026-08-15 09:44:17",
            ),
            (
                6,
                "ACC-1006",
                "Vendor Clearing",
                "Clearing",
                "USD",
                -412_000,
                -118_400,
                true,
                "2026-08-14 14:21:08",
            ),
            (
                7,
                "ACC-1007",
                "Tax Escrow Vault",
                "Reserve",
                "USD",
                3_850_000,
                520_000,
                true,
                "2026-08-15 08:02:55",
            ),
            (
                8,
                "ACC-1008",
                "Legacy Merchant Pool",
                "Clearing",
                "USD",
                0,
                0,
                false,
                "2026-07-01 00:00:00",
            ),
        ];

        let rows = raw_rows
            .into_iter()
            .map(
                |(id, code, name, kind, currency, balance, delta, active, updated)| DataRow {
                    id,
                    cells: vec![
                        CellValue::Integer(id as i64),
                        CellValue::Text(code.to_owned()),
                        CellValue::Text(name.to_owned()),
                        CellValue::Text(kind.to_owned()),
                        CellValue::Text(currency.to_owned()),
                        CellValue::AmountCents(balance),
                        CellValue::AmountCents(delta),
                        CellValue::Boolean(active),
                        CellValue::Timestamp(updated.to_owned()),
                    ],
                },
            )
            .collect();

        let meta = DatasetMeta {
            id: "accounts".to_owned(),
            display_name: "accounts".to_owned(),
            description: "Treasury, operating, payroll, and clearing account balances".to_owned(),
            row_count: 0,
        };

        self.insert_dataset(meta, schema, rows)
    }

    fn seed_queries(&mut self) -> Result<(), IdbxError> {
        let schema = DatasetSchema {
            dataset: "queries".to_owned(),
            columns: vec![
                ColumnDef::new("id", ColumnKind::Integer).with_width_hint(72.0),
                ColumnDef::new("executed_at", ColumnKind::Timestamp).with_width_hint(168.0),
                ColumnDef::new("dataset", ColumnKind::Text).with_width_hint(128.0),
                ColumnDef::new("statement", ColumnKind::Text).with_width_hint(320.0),
                ColumnDef::new("duration_ms", ColumnKind::Float).with_width_hint(110.0),
                ColumnDef::new("rows_returned", ColumnKind::Integer).with_width_hint(116.0),
                ColumnDef::new("cached", ColumnKind::Boolean).with_width_hint(84.0),
            ],
        };

        let raw_rows: Vec<(u64, &str, &str, &str, f64, i64, bool)> = vec![
            (
                1,
                "2026-08-16 09:02:10",
                "transactions",
                "SELECT * FROM transactions WHERE amount > 0 ORDER BY timestamp DESC",
                1.42,
                7,
                true,
            ),
            (
                2,
                "2026-08-16 09:05:44",
                "transactions",
                "SELECT counterparty, amount FROM transactions WHERE category = 'Cloud Infra'",
                0.85,
                5,
                true,
            ),
            (
                3,
                "2026-08-16 09:11:19",
                "accounts",
                "SELECT code, name, balance FROM accounts WHERE active = true ORDER BY balance DESC",
                0.64,
                7,
                false,
            ),
            (
                4,
                "2026-08-16 09:18:03",
                "transactions",
                "WHERE cleared = false OR amount < -500",
                1.18,
                6,
                false,
            ),
            (
                5,
                "2026-08-16 09:24:51",
                "transactions",
                "SELECT id, timestamp, counterparty, amount FROM transactions LIMIT 10",
                0.52,
                10,
                true,
            ),
            (
                6,
                "2026-08-16 09:31:07",
                "accounts",
                "WHERE monthly_delta < 0 ORDER BY monthly_delta ASC",
                0.49,
                4,
                true,
            ),
            (
                7,
                "2026-08-16 09:42:30",
                "transactions",
                "SELECT * FROM transactions WHERE counterparty LIKE '%Cloud%'",
                0.93,
                1,
                false,
            ),
            (
                8,
                "2026-08-16 09:50:12",
                "queries",
                "SELECT id, dataset, duration_ms FROM queries WHERE duration_ms < 1.0",
                0.38,
                5,
                true,
            ),
            (
                9,
                "2026-08-16 10:04:29",
                "transactions",
                "WHERE category CONTAINS 'Invoice' AND cleared = true",
                0.76,
                3,
                false,
            ),
            (
                10,
                "2026-08-16 10:15:58",
                "accounts",
                "SELECT * FROM accounts WHERE balance >= $10,000.00",
                0.61,
                6,
                true,
            ),
        ];

        let rows = raw_rows
            .into_iter()
            .map(
                |(id, executed_at, dataset, statement, duration_ms, rows_returned, cached)| {
                    DataRow {
                        id,
                        cells: vec![
                            CellValue::Integer(id as i64),
                            CellValue::Timestamp(executed_at.to_owned()),
                            CellValue::Text(dataset.to_owned()),
                            CellValue::Text(statement.to_owned()),
                            CellValue::Float(duration_ms),
                            CellValue::Integer(rows_returned),
                            CellValue::Boolean(cached),
                        ],
                    }
                },
            )
            .collect();

        let meta = DatasetMeta {
            id: "queries".to_owned(),
            display_name: "queries".to_owned(),
            description: "Recent interactive query executions, timings, and cache metrics"
                .to_owned(),
            row_count: 0,
        };

        self.insert_dataset(meta, schema, rows)
    }
}

impl DataSource for InMemoryDataSource {
    fn list_datasets(&self) -> Vec<DatasetMeta> {
        self.datasets.iter().map(|ds| ds.meta.clone()).collect()
    }

    fn schema(&self, dataset: &str) -> Result<DatasetSchema, IdbxError> {
        Ok(self.find_dataset(dataset)?.schema.clone())
    }

    fn query(&self, dataset: &str, plan: &QueryPlan) -> Result<QueryResult, IdbxError> {
        let target_name = plan.dataset.as_deref().unwrap_or(dataset);
        let stored = self.find_dataset(target_name)?;
        let schema = &stored.schema;

        let projection_indices = resolve_projection(schema, plan.select_columns.as_deref())?;
        let compiled_filter = match &plan.filter {
            Some(pred) => Some(compile_predicate(pred, schema)?),
            None => None,
        };
        let sort_spec = match &plan.sort {
            Some(spec) => {
                let idx = schema
                    .column_index(&spec.column)
                    .ok_or_else(|| IdbxError::UnknownColumn {
                        dataset: schema.dataset.clone(),
                        column: spec.column.clone(),
                    })?;
                Some((idx, spec.direction))
            }
            None => None,
        };

        let free_text_lower = plan
            .free_text
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase);

        let mut matching: Vec<&DataRow> = stored
            .rows
            .iter()
            .filter(|row| {
                let filter_ok = match &compiled_filter {
                    Some(pred) => eval_compiled(pred, row) == Some(true),
                    None => true,
                };
                if !filter_ok {
                    return false;
                }
                match &free_text_lower {
                    Some(needle) => row_matches_free_text(row, needle),
                    None => true,
                }
            })
            .collect();

        let total_matching = matching.len();

        if let Some((col_idx, direction)) = sort_spec {
            matching.sort_by(|a, b| {
                let ord = a.cells[col_idx].cmp_typed(&b.cells[col_idx]);
                match direction {
                    SortDirection::Asc => ord,
                    SortDirection::Desc => ord.reverse(),
                }
            });
        }

        if let Some(limit) = plan.limit {
            matching.truncate(limit);
        }

        let columns = projection_indices
            .iter()
            .map(|&idx| schema.columns[idx].clone())
            .collect();

        let rows = matching
            .into_iter()
            .map(|row| DataRow {
                id: row.id,
                cells: projection_indices
                    .iter()
                    .map(|&idx| row.cells[idx].clone())
                    .collect(),
            })
            .collect();

        Ok(QueryResult {
            dataset: schema.dataset.clone(),
            columns,
            rows,
            total_matching,
            total_rows: stored.rows.len(),
        })
    }

    fn summary(&self, dataset: &str) -> Result<DatasetSummary, IdbxError> {
        let stored = self.find_dataset(dataset)?;
        let amount_indices: Vec<usize> = stored
            .schema
            .columns
            .iter()
            .enumerate()
            .filter(|(_, col)| col.kind == ColumnKind::AmountCents)
            .map(|(idx, _)| idx)
            .collect();

        let mut positive_sum: i64 = 0;
        let mut negative_sum: i64 = 0;

        if let Some(&primary_amount_idx) = amount_indices.first() {
            for row in &stored.rows {
                if let Some(CellValue::AmountCents(cents)) = row.cells.get(primary_amount_idx) {
                    if *cents > 0 {
                        positive_sum = positive_sum.saturating_add(*cents);
                    } else if *cents < 0 {
                        negative_sum = negative_sum.saturating_add(*cents);
                    }
                }
            }
        }

        Ok(DatasetSummary {
            dataset: stored.schema.dataset.clone(),
            row_count: stored.rows.len(),
            column_count: stored.schema.columns.len(),
            positive_amount_sum_cents: positive_sum,
            negative_amount_sum_cents: negative_sum,
            net_amount_cents: positive_sum.saturating_add(negative_sum),
        })
    }

    fn create_table(
        &mut self,
        name: &str,
        description: &str,
        columns: &[ColumnDef],
    ) -> Result<(), IdbxError> {
        validate_sql_identifier(name)?;
        validate_columns_unique(name, columns)?;
        let key = name.to_ascii_lowercase();
        if self.index.contains_key(&key) {
            return Err(IdbxError::DatasetAlreadyExists(name.to_owned()));
        }
        let meta = DatasetMeta {
            id: name.to_owned(),
            display_name: name.to_owned(),
            description: description.to_owned(),
            row_count: 0,
        };
        let schema = DatasetSchema {
            dataset: name.to_owned(),
            columns: columns.to_vec(),
        };
        self.insert_dataset(meta, schema, Vec::new())
    }

    fn add_column(&mut self, dataset: &str, column: &ColumnDef) -> Result<(), IdbxError> {
        validate_sql_identifier(&column.name)?;
        let stored = self.find_dataset_mut(dataset)?;
        if stored.schema.column(&column.name).is_some() {
            return Err(IdbxError::ColumnAlreadyExists {
                dataset: stored.schema.dataset.clone(),
                column: column.name.clone(),
            });
        }
        let default_cell = CellValue::default_for_column(column);
        stored.schema.columns.push(column.clone());
        for row in &mut stored.rows {
            row.cells.push(default_cell.clone());
        }
        Ok(())
    }

    fn insert_row(&mut self, dataset: &str, cells: &[CellValue]) -> Result<u64, IdbxError> {
        let stored = self.find_dataset_mut(dataset)?;
        let has_pk = has_auto_id_pk(&stored.schema);
        let next_id = next_auto_row_id(&stored.rows, has_pk);

        let (row_id, row_cells) = if cells.is_empty() {
            let generated = stored
                .schema
                .columns
                .iter()
                .enumerate()
                .map(|(idx, col)| {
                    if idx == 0 && has_pk {
                        CellValue::Integer(next_id as i64)
                    } else {
                        CellValue::default_for_column(col)
                    }
                })
                .collect();
            (next_id, generated)
        } else if has_pk && cells.len() == stored.schema.columns.len() && cells[0].is_null() {
            for (col, cell) in stored.schema.columns.iter().zip(cells.iter()).skip(1) {
                validate_cell_for_column(col, cell)?;
            }
            let mut row_cells = cells.to_vec();
            row_cells[0] = CellValue::Integer(next_id as i64);
            (next_id, row_cells)
        } else {
            validate_row_cells(&stored.schema, cells)?;
            let row_id = if has_pk && let Some(CellValue::Integer(explicit_id)) = cells.first() {
                let candidate = *explicit_id as u64;
                if stored.rows.iter().any(|r| r.id == candidate) {
                    return Err(IdbxError::UnsupportedOperation(format!(
                        "duplicate primary key id {explicit_id} in dataset '{}'",
                        stored.schema.dataset
                    )));
                }
                candidate
            } else {
                next_id
            };
            (row_id, cells.to_vec())
        };

        stored.rows.push(DataRow {
            id: row_id,
            cells: row_cells,
        });
        stored.meta.row_count = stored.rows.len();
        Ok(row_id)
    }

    fn update_cell(
        &mut self,
        dataset: &str,
        row_id: u64,
        column: &str,
        value: CellValue,
    ) -> Result<(), IdbxError> {
        let stored = self.find_dataset_mut(dataset)?;
        let ds_name = stored.schema.dataset.clone();
        let col_idx =
            stored
                .schema
                .column_index(column)
                .ok_or_else(|| IdbxError::UnknownColumn {
                    dataset: ds_name.clone(),
                    column: column.to_owned(),
                })?;
        validate_cell_for_column(&stored.schema.columns[col_idx], &value)?;

        let new_pk_row_id = if col_idx == 0
            && has_auto_id_pk(&stored.schema)
            && let CellValue::Integer(new_id) = value
        {
            let candidate = new_id as u64;
            if candidate != row_id && stored.rows.iter().any(|r| r.id == candidate) {
                return Err(IdbxError::UnsupportedOperation(format!(
                    "duplicate primary key id {new_id} in dataset '{ds_name}'"
                )));
            }
            Some(candidate)
        } else {
            None
        };

        let row = stored
            .rows
            .iter_mut()
            .find(|r| r.id == row_id)
            .ok_or(IdbxError::UnknownRow {
                dataset: ds_name,
                row_id,
            })?;
        row.cells[col_idx] = value;
        if let Some(new_row_id) = new_pk_row_id {
            row.id = new_row_id;
        }
        Ok(())
    }

    fn delete_rows(&mut self, dataset: &str, row_ids: &[u64]) -> Result<usize, IdbxError> {
        let stored = self.find_dataset_mut(dataset)?;
        if row_ids.is_empty() {
            return Ok(0);
        }
        let before = stored.rows.len();
        stored.rows.retain(|r| !row_ids.contains(&r.id));
        let deleted = before.saturating_sub(stored.rows.len());
        stored.meta.row_count = stored.rows.len();
        Ok(deleted)
    }

    fn replace_or_import_table(
        &mut self,
        meta: DatasetMeta,
        schema: DatasetSchema,
        rows: Vec<Vec<CellValue>>,
    ) -> Result<(), IdbxError> {
        validate_sql_identifier(&meta.id)?;
        validate_columns_unique(&schema.dataset, &schema.columns)?;
        for row_cells in &rows {
            validate_row_cells(&schema, row_cells)?;
        }
        let use_id_pk = can_use_id_primary_key(&schema, &rows);
        let data_rows = rows
            .into_iter()
            .enumerate()
            .map(|(idx, cells)| {
                let id = if use_id_pk && let Some(CellValue::Integer(id_val)) = cells.first() {
                    *id_val as u64
                } else {
                    (idx as u64) + 1
                };
                DataRow { id, cells }
            })
            .collect();
        self.insert_dataset(meta, schema, data_rows)
    }
}

fn has_auto_id_pk(schema: &DatasetSchema) -> bool {
    schema.columns.first().is_some_and(|col| {
        col.name.eq_ignore_ascii_case("id") && col.kind == ColumnKind::Integer && !col.nullable
    })
}

fn next_auto_row_id(rows: &[DataRow], has_pk: bool) -> u64 {
    if has_pk {
        let max_signed = rows.iter().map(|r| r.id as i64).max().unwrap_or(0);
        if max_signed < 0 {
            1
        } else {
            max_signed.saturating_add(1) as u64
        }
    } else {
        rows.iter().map(|r| r.id).max().unwrap_or(0).saturating_add(1)
    }
}

fn can_use_id_primary_key(schema: &DatasetSchema, rows: &[Vec<CellValue>]) -> bool {
    if !has_auto_id_pk(schema) {
        return false;
    }
    let mut seen = HashSet::with_capacity(rows.len());
    for row in rows {
        let Some(CellValue::Integer(id_val)) = row.first() else {
            return false;
        };
        if !seen.insert(*id_val) {
            return false;
        }
    }
    true
}

fn validate_columns_unique(dataset: &str, columns: &[ColumnDef]) -> Result<(), IdbxError> {
    if columns.is_empty() {
        return Err(IdbxError::InvalidIdentifier {
            name: dataset.to_owned(),
            message: "table must define at least one column".to_owned(),
        });
    }
    let mut seen = HashSet::new();
    for col in columns {
        validate_sql_identifier(&col.name)?;
        let key = col.name.to_ascii_lowercase();
        if !seen.insert(key) {
            return Err(IdbxError::ColumnAlreadyExists {
                dataset: dataset.to_owned(),
                column: col.name.clone(),
            });
        }
    }
    Ok(())
}

fn validate_row_cells(schema: &DatasetSchema, cells: &[CellValue]) -> Result<(), IdbxError> {
    if cells.len() != schema.columns.len() {
        return Err(IdbxError::TypeMismatch {
            column: schema.dataset.clone(),
            expected: format!("{} columns", schema.columns.len()),
            found: format!("{} cells", cells.len()),
        });
    }
    for (col, cell) in schema.columns.iter().zip(cells.iter()) {
        validate_cell_for_column(col, cell)?;
    }
    Ok(())
}

fn validate_cell_for_column(col: &ColumnDef, cell: &CellValue) -> Result<(), IdbxError> {
    match cell.kind() {
        None if col.nullable => Ok(()),
        None => Err(IdbxError::TypeMismatch {
            column: col.name.clone(),
            expected: col.kind.to_string(),
            found: "null".to_owned(),
        }),
        Some(kind) if kind == col.kind => Ok(()),
        Some(kind) => Err(IdbxError::TypeMismatch {
            column: col.name.clone(),
            expected: col.kind.to_string(),
            found: kind.to_string(),
        }),
    }
}

fn resolve_projection(
    schema: &DatasetSchema,
    select_columns: Option<&[String]>,
) -> Result<Vec<usize>, IdbxError> {
    match select_columns {
        None => Ok((0..schema.columns.len()).collect()),
        Some(cols) => {
            let mut indices = Vec::with_capacity(cols.len());
            for name in cols {
                let idx = schema
                    .column_index(name)
                    .ok_or_else(|| IdbxError::UnknownColumn {
                        dataset: schema.dataset.clone(),
                        column: name.clone(),
                    })?;
                indices.push(idx);
            }
            Ok(indices)
        }
    }
}

enum CompiledPredicate {
    Comparison {
        col_idx: usize,
        check: CompiledCheck,
    },
    Binary {
        left: Box<CompiledPredicate>,
        op: LogicalOp,
        right: Box<CompiledPredicate>,
    },
    Not(Box<CompiledPredicate>),
}

enum CompiledCheck {
    IsNull,
    IsNotNull,
    Like(String),
    Contains(String),
    TextCmp(CompareOp, String),
    IntCmp(CompareOp, i64),
    FloatCmp(CompareOp, f64),
    AmountCmp(CompareOp, i64),
    BoolEq(bool, bool),
}

fn compile_predicate(
    pred: &Predicate,
    schema: &DatasetSchema,
) -> Result<CompiledPredicate, IdbxError> {
    match pred {
        Predicate::Binary { left, op, right } => Ok(CompiledPredicate::Binary {
            left: Box::new(compile_predicate(left, schema)?),
            op: *op,
            right: Box::new(compile_predicate(right, schema)?),
        }),
        Predicate::Not(inner) => Ok(CompiledPredicate::Not(Box::new(compile_predicate(
            inner, schema,
        )?))),
        Predicate::Comparison { column, op, value } => {
            let col_idx = schema
                .column_index(column)
                .ok_or_else(|| IdbxError::UnknownColumn {
                    dataset: schema.dataset.clone(),
                    column: column.clone(),
                })?;
            let col = &schema.columns[col_idx];
            let check = compile_check(col, *op, value)?;
            Ok(CompiledPredicate::Comparison { col_idx, check })
        }
    }
}

fn compile_check(
    col: &ColumnDef,
    op: CompareOp,
    value: &FilterLiteral,
) -> Result<CompiledCheck, IdbxError> {
    if matches!(value, FilterLiteral::Null) {
        return match op {
            CompareOp::Eq => Ok(CompiledCheck::IsNull),
            CompareOp::Ne => Ok(CompiledCheck::IsNotNull),
            _ => Err(IdbxError::TypeMismatch {
                column: col.name.clone(),
                expected: "equality operator (= or !=) for NULL".to_owned(),
                found: format!("{op:?}"),
            }),
        };
    }

    if matches!(op, CompareOp::Like | CompareOp::Contains) {
        let FilterLiteral::Text(pattern) = value else {
            return Err(IdbxError::TypeMismatch {
                column: col.name.clone(),
                expected: "text pattern".to_owned(),
                found: describe_literal(value),
            });
        };
        if !matches!(col.kind, ColumnKind::Text | ColumnKind::Timestamp) {
            return Err(IdbxError::TypeMismatch {
                column: col.name.clone(),
                expected: "text or timestamp column for LIKE/CONTAINS".to_owned(),
                found: col.kind.to_string(),
            });
        }
        let lower = pattern.to_lowercase();
        return Ok(match op {
            CompareOp::Like => CompiledCheck::Like(lower),
            _ => CompiledCheck::Contains(lower),
        });
    }

    match (col.kind, value) {
        (ColumnKind::Text | ColumnKind::Timestamp, FilterLiteral::Text(text)) => {
            Ok(CompiledCheck::TextCmp(op, text.clone()))
        }
        (
            ColumnKind::Integer,
            FilterLiteral::Number {
                raw,
                has_currency: false,
            },
        ) => {
            let parsed = raw.parse::<i64>().map_err(|_| IdbxError::TypeMismatch {
                column: col.name.clone(),
                expected: "integer".to_owned(),
                found: raw.clone(),
            })?;
            Ok(CompiledCheck::IntCmp(op, parsed))
        }
        (
            ColumnKind::Float,
            FilterLiteral::Number {
                raw,
                has_currency: false,
            },
        ) => {
            let parsed = raw
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| IdbxError::TypeMismatch {
                    column: col.name.clone(),
                    expected: "float".to_owned(),
                    found: raw.clone(),
                })?;
            Ok(CompiledCheck::FloatCmp(op, parsed))
        }
        (ColumnKind::AmountCents, FilterLiteral::Number { raw, .. }) => {
            let cents = parse_amount_cents(raw).ok_or_else(|| IdbxError::TypeMismatch {
                column: col.name.clone(),
                expected: "monetary amount (at most 2 decimal places)".to_owned(),
                found: raw.clone(),
            })?;
            Ok(CompiledCheck::AmountCmp(op, cents))
        }
        (ColumnKind::Boolean, FilterLiteral::Boolean(b)) => match op {
            CompareOp::Eq => Ok(CompiledCheck::BoolEq(true, *b)),
            CompareOp::Ne => Ok(CompiledCheck::BoolEq(false, *b)),
            _ => Err(IdbxError::TypeMismatch {
                column: col.name.clone(),
                expected: "= or != for boolean".to_owned(),
                found: format!("{op:?}"),
            }),
        },
        _ => Err(IdbxError::TypeMismatch {
            column: col.name.clone(),
            expected: col.kind.to_string(),
            found: describe_literal(value),
        }),
    }
}

fn describe_literal(value: &FilterLiteral) -> String {
    match value {
        FilterLiteral::Text(_) => "text".to_owned(),
        FilterLiteral::Number {
            has_currency: true, ..
        } => "currency amount".to_owned(),
        FilterLiteral::Number {
            has_currency: false,
            ..
        } => "number".to_owned(),
        FilterLiteral::Boolean(_) => "boolean".to_owned(),
        FilterLiteral::Null => "null".to_owned(),
    }
}

fn eval_compiled(pred: &CompiledPredicate, row: &DataRow) -> Option<bool> {
    match pred {
        CompiledPredicate::Binary { left, op, right } => match op {
            LogicalOp::And => match (eval_compiled(left, row), eval_compiled(right, row)) {
                (Some(false), _) | (_, Some(false)) => Some(false),
                (Some(true), Some(true)) => Some(true),
                _ => None,
            },
            LogicalOp::Or => match (eval_compiled(left, row), eval_compiled(right, row)) {
                (Some(true), _) | (_, Some(true)) => Some(true),
                (Some(false), Some(false)) => Some(false),
                _ => None,
            },
        },
        CompiledPredicate::Not(inner) => eval_compiled(inner, row).map(|b| !b),
        CompiledPredicate::Comparison { col_idx, check } => {
            let cell = row.cells.get(*col_idx)?;
            eval_check(check, cell)
        }
    }
}

fn eval_check(check: &CompiledCheck, cell: &CellValue) -> Option<bool> {
    match (check, cell) {
        (CompiledCheck::IsNull, CellValue::Null) => Some(true),
        (CompiledCheck::IsNull, _) => Some(false),
        (CompiledCheck::IsNotNull, CellValue::Null) => Some(false),
        (CompiledCheck::IsNotNull, _) => Some(true),
        (_, CellValue::Null) => None,
        (CompiledCheck::Like(pat), CellValue::Text(s) | CellValue::Timestamp(s)) => {
            Some(like_match(&s.to_lowercase(), pat))
        }
        (CompiledCheck::Contains(sub), CellValue::Text(s) | CellValue::Timestamp(s)) => {
            Some(s.to_lowercase().contains(sub))
        }
        (CompiledCheck::TextCmp(op, rhs), CellValue::Text(lhs) | CellValue::Timestamp(lhs)) => {
            Some(compare_ord(*op, lhs.as_str().cmp(rhs.as_str())))
        }
        (CompiledCheck::IntCmp(op, rhs), CellValue::Integer(lhs)) => {
            Some(compare_ord(*op, lhs.cmp(rhs)))
        }
        (CompiledCheck::FloatCmp(op, rhs), CellValue::Float(lhs)) => {
            Some(compare_ord(*op, lhs.total_cmp(rhs)))
        }
        (CompiledCheck::AmountCmp(op, rhs), CellValue::AmountCents(lhs)) => {
            Some(compare_ord(*op, lhs.cmp(rhs)))
        }
        (CompiledCheck::BoolEq(expect_equal, rhs), CellValue::Boolean(lhs)) => Some(if *expect_equal {
            lhs == rhs
        } else {
            lhs != rhs
        }),
        _ => Some(false),
    }
}

fn compare_ord(op: CompareOp, ord: Ordering) -> bool {
    match op {
        CompareOp::Eq => ord == Ordering::Equal,
        CompareOp::Ne => ord != Ordering::Equal,
        CompareOp::Gt => ord == Ordering::Greater,
        CompareOp::Gte => ord != Ordering::Less,
        CompareOp::Lt => ord == Ordering::Less,
        CompareOp::Lte => ord != Ordering::Greater,
        CompareOp::Like | CompareOp::Contains => false,
    }
}

fn like_match(text: &str, pattern: &str) -> bool {
    let t: Vec<char> = text.chars().collect();
    let p: Vec<char> = pattern.chars().collect();
    let (mut ti, mut pi) = (0usize, 0usize);
    let mut star_pi: Option<usize> = None;
    let mut star_ti = 0usize;

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '_' || p[pi] == t[ti]) {
            ti += 1;
            pi += 1;
        } else if pi < p.len() && p[pi] == '%' {
            star_pi = Some(pi);
            star_ti = ti;
            pi += 1;
        } else if let Some(sp) = star_pi {
            pi = sp + 1;
            star_ti += 1;
            ti = star_ti;
        } else {
            return false;
        }
    }

    while pi < p.len() && p[pi] == '%' {
        pi += 1;
    }

    pi == p.len()
}

fn row_matches_free_text(row: &DataRow, needle_lower: &str) -> bool {
    row.cells
        .iter()
        .any(|cell| !cell.is_null() && cell.format_display().to_lowercase().contains(needle_lower))
}

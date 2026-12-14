use std::collections::{HashMap, HashSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use rusqlite::functions::FunctionFlags;
use rusqlite::types::{Value, ValueRef};
use rusqlite::{Connection, OptionalExtension};

use crate::data::model::{
    CellValue, ColumnDef, ColumnKind, CompareOp, DataRow, DataSource, DatasetMeta, DatasetSchema,
    DatasetSummary, FilterLiteral, LogicalOp, Predicate, QueryPlan, QueryResult, SortDirection,
    parse_amount_cents, validate_sql_identifier,
};
use crate::error::IdbxError;

pub struct SqliteDataSource {
    conn: Mutex<Connection>,
    path: Option<PathBuf>,
}

impl SqliteDataSource {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, IdbxError> {
        let path_ref = path.as_ref();
        if let Some(parent) = path_ref.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|source| IdbxError::FileIo {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let conn = Connection::open(path_ref)?;
        configure_connection(&conn)?;
        ensure_meta_tables(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
            path: Some(path_ref.to_path_buf()),
        })
    }

    pub fn open_external(path: impl AsRef<Path>) -> Result<Self, IdbxError> {
        let path_ref = path.as_ref();
        if !path_ref.is_file() {
            return Err(IdbxError::FileIo {
                path: path_ref.to_path_buf(),
                source: std::io::Error::new(ErrorKind::NotFound, "SQLite database file not found"),
            });
        }
        let conn = Connection::open(path_ref)?;
        configure_connection(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
            path: Some(path_ref.to_path_buf()),
        })
    }

    pub fn open_in_memory() -> Result<Self, IdbxError> {
        let conn = Connection::open_in_memory()?;
        configure_connection(&conn)?;
        ensure_meta_tables(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
            path: None,
        })
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    fn lock_conn(&self) -> Result<MutexGuard<'_, Connection>, IdbxError> {
        self.conn
            .lock()
            .map_err(|_| IdbxError::UnsupportedOperation("database mutex poisoned".to_owned()))
    }
}

fn configure_connection(conn: &Connection) -> Result<(), IdbxError> {
    conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    let flags = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
    conn.create_scalar_function("idbx_lower", 1, flags, |ctx| match ctx.get_raw(0) {
        ValueRef::Null => Ok(Value::Null),
        ValueRef::Text(bytes) => Ok(Value::Text(String::from_utf8_lossy(bytes).to_lowercase())),
        ValueRef::Integer(i) => Ok(Value::Text(i.to_string())),
        ValueRef::Real(f) => Ok(Value::Text(f.to_string())),
        ValueRef::Blob(_) => Ok(Value::Null),
    })?;
    conn.create_scalar_function("idbx_amount_cents", 1, flags, |ctx| {
        match ctx.get_raw(0) {
            ValueRef::Null => Ok(Value::Null),
            ValueRef::Integer(i) => Ok(Value::Integer(i)),
            ValueRef::Real(f) if f.is_finite() => {
                Ok(Value::Integer((f * 100.0).round() as i64))
            }
            ValueRef::Real(_) => Ok(Value::Null),
            ValueRef::Text(bytes) => {
                let text = String::from_utf8_lossy(bytes);
                Ok(parse_amount_cents(&text).map_or(Value::Null, Value::Integer))
            }
            ValueRef::Blob(_) => Ok(Value::Null),
        }
    })?;
    Ok(())
}

fn ensure_meta_tables(conn: &Connection) -> Result<(), IdbxError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS _idbx_meta_datasets (
            id TEXT PRIMARY KEY,
            display_name TEXT NOT NULL,
            description TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS _idbx_meta_columns (
            dataset TEXT NOT NULL,
            col_index INTEGER NOT NULL,
            name TEXT NOT NULL,
            kind TEXT NOT NULL,
            nullable INTEGER NOT NULL,
            width_hint REAL NOT NULL,
            PRIMARY KEY (dataset, col_index)
        );",
    )?;
    Ok(())
}

fn meta_table_exists(conn: &Connection, table: &str) -> bool {
    conn.query_row(
        "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1 LIMIT 1",
        [table],
        |_| Ok(()),
    )
    .optional()
    .ok()
    .flatten()
    .is_some()
}

fn quote_ident(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

fn list_user_table_names(conn: &Connection) -> Result<Vec<String>, IdbxError> {
    let mut stmt = conn.prepare(
        "SELECT name FROM sqlite_master
         WHERE type = 'table'
           AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\'
           AND name NOT LIKE '\\_idbx\\_meta\\_%' ESCAPE '\\'
         ORDER BY rowid ASC",
    )?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
    let mut names = Vec::new();
    for item in rows {
        names.push(item?);
    }
    Ok(names)
}

fn resolve_table_name(conn: &Connection, dataset: &str) -> Result<String, IdbxError> {
    let names = list_user_table_names(conn)?;
    if let Some(exact) = names.iter().find(|n| n.as_str() == dataset) {
        return Ok(exact.clone());
    }
    names
        .into_iter()
        .find(|n| n.eq_ignore_ascii_case(dataset))
        .ok_or_else(|| IdbxError::UnknownDataset(dataset.to_owned()))
}

struct PragmaCol {
    name: String,
    decl_type: String,
    notnull: bool,
    pk: i64,
}

fn read_pragma_table_info(conn: &Connection, table_name: &str) -> Result<Vec<PragmaCol>, IdbxError> {
    let q = quote_ident(table_name);
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({q})"))?;
    let rows = stmt.query_map([], |row| {
        Ok(PragmaCol {
            name: row.get::<_, String>(1)?,
            decl_type: row.get::<_, String>(2)?,
            notnull: row.get::<_, i64>(3)? != 0,
            pk: row.get::<_, i64>(5)?,
        })
    })?;
    let mut cols = Vec::new();
    for item in rows {
        cols.push(item?);
    }
    Ok(cols)
}

fn load_meta_columns(
    conn: &Connection,
    table_name: &str,
) -> Result<HashMap<String, ColumnDef>, IdbxError> {
    let mut map = HashMap::new();
    if !meta_table_exists(conn, "_idbx_meta_columns") {
        return Ok(map);
    }
    let mut stmt = conn.prepare(
        "SELECT name, kind, nullable, width_hint
         FROM _idbx_meta_columns
         WHERE LOWER(dataset) = LOWER(?1)
         ORDER BY col_index ASC",
    )?;
    let rows = stmt.query_map([table_name], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, i64>(2)? != 0,
            row.get::<_, f64>(3)? as f32,
        ))
    })?;
    for item in rows {
        let (name, kind_raw, nullable, width_hint) = item?;
        let kind = ColumnKind::from_meta_str(&kind_raw).unwrap_or(ColumnKind::Text);
        let col = ColumnDef::new(name.clone(), kind)
            .with_nullable(nullable)
            .with_width_hint(width_hint);
        map.insert(name.to_ascii_lowercase(), col);
    }
    Ok(map)
}

fn infer_column_kind(decl_type: &str) -> ColumnKind {
    let upper = decl_type.trim().to_ascii_uppercase();
    if upper.contains("BOOL") {
        ColumnKind::Boolean
    } else if upper.contains("AMOUNT") || upper.contains("MONEY") || upper.contains("CURRENCY") {
        ColumnKind::AmountCents
    } else if upper.contains("TIMESTAMP") || upper.contains("DATETIME") {
        ColumnKind::Timestamp
    } else if upper.contains("INT") {
        ColumnKind::Integer
    } else if upper.contains("REAL") || upper.contains("FLOA") || upper.contains("DOUB") {
        ColumnKind::Float
    } else {
        ColumnKind::Text
    }
}

fn is_integer_pk_col(col: &PragmaCol, pk_count: usize, has_rowid: bool) -> bool {
    has_rowid
        && pk_count == 1
        && col.pk == 1
        && col.decl_type.trim().eq_ignore_ascii_case("INTEGER")
}

fn table_has_pk_index(conn: &Connection, table_name: &str) -> bool {
    let q = quote_ident(table_name);
    let Ok(mut stmt) = conn.prepare(&format!("PRAGMA index_list({q})")) else {
        return false;
    };
    let Ok(rows) = stmt.query_map([], |row| row.get::<_, String>(3)) else {
        return false;
    };
    rows.flatten().any(|origin| origin == "pk")
}

fn rowid_alias_for_table(
    conn: &Connection,
    table_name: &str,
    pragma_cols: &[PragmaCol],
) -> Option<&'static str> {
    let q = quote_ident(table_name);
    for candidate in ["rowid", "_rowid_", "oid"] {
        if pragma_cols
            .iter()
            .any(|c| c.name.eq_ignore_ascii_case(candidate))
        {
            continue;
        }
        if conn
            .prepare(&format!("SELECT {candidate} FROM {q} LIMIT 0"))
            .is_ok()
        {
            return Some(candidate);
        }
    }
    let pk_count = pragma_cols.iter().filter(|c| c.pk > 0).count();
    if pk_count == 1 && !table_has_pk_index(conn, table_name) {
        for candidate in ["rowid", "_rowid_", "oid"] {
            if pragma_cols.iter().any(|c| {
                c.name.eq_ignore_ascii_case(candidate)
                    && c.pk == 1
                    && c.decl_type.trim().eq_ignore_ascii_case("INTEGER")
            }) {
                return Some(candidate);
            }
        }
    }
    None
}

fn load_schema_with_conn(conn: &Connection, dataset: &str) -> Result<DatasetSchema, IdbxError> {
    let table_name = resolve_table_name(conn, dataset)?;
    let pragma_cols = read_pragma_table_info(conn, &table_name)?;
    let meta_cols = load_meta_columns(conn, &table_name)?;
    let pk_count = pragma_cols.iter().filter(|c| c.pk > 0).count();
    let has_rowid = rowid_alias_for_table(conn, &table_name, &pragma_cols).is_some();

    let columns = pragma_cols
        .into_iter()
        .map(|pc| {
            if let Some(meta) = meta_cols.get(&pc.name.to_ascii_lowercase()) {
                let mut col = meta.clone();
                col.name = pc.name;
                col
            } else {
                let kind = infer_column_kind(&pc.decl_type);
                let nullable = !pc.notnull && !is_integer_pk_col(&pc, pk_count, has_rowid);
                ColumnDef::new(pc.name, kind).with_nullable(nullable)
            }
        })
        .collect();

    Ok(DatasetSchema {
        dataset: table_name,
        columns,
    })
}

fn sqlite_col_type(kind: ColumnKind) -> &'static str {
    match kind {
        ColumnKind::Text | ColumnKind::Timestamp => "TEXT",
        ColumnKind::Integer | ColumnKind::AmountCents | ColumnKind::Boolean => "INTEGER",
        ColumnKind::Float => "REAL",
    }
}

fn cell_to_sql_value(cell: &CellValue) -> Value {
    match cell {
        CellValue::Null => Value::Null,
        CellValue::Text(s) | CellValue::Timestamp(s) => Value::Text(s.clone()),
        CellValue::Integer(i) => Value::Integer(*i),
        CellValue::Float(f) => Value::Real(*f),
        CellValue::AmountCents(cents) => Value::Integer(*cents),
        CellValue::Boolean(b) => Value::Integer(if *b { 1 } else { 0 }),
    }
}

fn value_ref_to_cell(val: ValueRef<'_>, kind: ColumnKind) -> CellValue {
    match val {
        ValueRef::Null => CellValue::Null,
        ValueRef::Integer(i) => match kind {
            ColumnKind::Integer => CellValue::Integer(i),
            ColumnKind::AmountCents => CellValue::AmountCents(i),
            ColumnKind::Boolean => CellValue::Boolean(i != 0),
            ColumnKind::Float => CellValue::Float(i as f64),
            ColumnKind::Text => CellValue::Text(i.to_string()),
            ColumnKind::Timestamp => CellValue::Timestamp(i.to_string()),
        },
        ValueRef::Real(f) => match kind {
            ColumnKind::Float => CellValue::Float(f),
            ColumnKind::Integer => CellValue::Integer(f as i64),
            ColumnKind::AmountCents => CellValue::AmountCents((f * 100.0).round() as i64),
            ColumnKind::Boolean => CellValue::Boolean(f != 0.0),
            ColumnKind::Text => CellValue::Text(f.to_string()),
            ColumnKind::Timestamp => CellValue::Timestamp(f.to_string()),
        },
        ValueRef::Text(bytes) => {
            let text = String::from_utf8_lossy(bytes).into_owned();
            match kind {
                ColumnKind::Text => CellValue::Text(text),
                ColumnKind::Timestamp => CellValue::Timestamp(text),
                ColumnKind::Integer => text
                    .trim()
                    .parse::<i64>()
                    .map(CellValue::Integer)
                    .unwrap_or(CellValue::Text(text)),
                ColumnKind::Float => text
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .map(CellValue::Float)
                    .unwrap_or(CellValue::Text(text)),
                ColumnKind::AmountCents => parse_amount_cents(&text)
                    .map(CellValue::AmountCents)
                    .unwrap_or(CellValue::Text(text)),
                ColumnKind::Boolean => match text.trim().to_ascii_lowercase().as_str() {
                    "true" | "1" | "yes" => CellValue::Boolean(true),
                    "false" | "0" | "no" => CellValue::Boolean(false),
                    _ => CellValue::Text(text),
                },
            }
        }
        ValueRef::Blob(bytes) => CellValue::Text(format!("<{} bytes>", bytes.len())),
    }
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
                let idx =
                    schema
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

fn compile_sql_predicate(
    pred: &Predicate,
    schema: &DatasetSchema,
    params: &mut Vec<Value>,
) -> Result<String, IdbxError> {
    match pred {
        Predicate::Binary { left, op, right } => {
            let l = compile_sql_predicate(left, schema, params)?;
            let r = compile_sql_predicate(right, schema, params)?;
            let joiner = match op {
                LogicalOp::And => "AND",
                LogicalOp::Or => "OR",
            };
            Ok(format!("({l} {joiner} {r})"))
        }
        Predicate::Not(inner) => {
            let inner_sql = compile_sql_predicate(inner, schema, params)?;
            Ok(format!("(NOT ({inner_sql}))"))
        }
        Predicate::Comparison { column, op, value } => {
            let col_idx =
                schema
                    .column_index(column)
                    .ok_or_else(|| IdbxError::UnknownColumn {
                        dataset: schema.dataset.clone(),
                        column: column.clone(),
                    })?;
            let col = &schema.columns[col_idx];
            compile_sql_comparison(col, *op, value, params)
        }
    }
}

fn compile_sql_comparison(
    col: &ColumnDef,
    op: CompareOp,
    value: &FilterLiteral,
    params: &mut Vec<Value>,
) -> Result<String, IdbxError> {
    let q_col = quote_ident(&col.name);

    if matches!(value, FilterLiteral::Null) {
        return match op {
            CompareOp::Eq => Ok(format!("{q_col} IS NULL")),
            CompareOp::Ne => Ok(format!("{q_col} IS NOT NULL")),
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
        let bind_val = match op {
            CompareOp::Like => pattern.to_lowercase(),
            _ => format!("%{}%", escape_like_literal(&pattern.to_lowercase())),
        };
        params.push(Value::Text(bind_val));
        let idx = params.len();
        return Ok(match op {
            CompareOp::Like => format!("idbx_lower(CAST({q_col} AS TEXT)) LIKE ?{idx}"),
            _ => format!("idbx_lower(CAST({q_col} AS TEXT)) LIKE ?{idx} ESCAPE '\\'"),
        });
    }

    let sql_op = match op {
        CompareOp::Eq => "=",
        CompareOp::Ne => "!=",
        CompareOp::Gt => ">",
        CompareOp::Gte => ">=",
        CompareOp::Lt => "<",
        CompareOp::Lte => "<=",
        CompareOp::Like | CompareOp::Contains => "=",
    };

    let bound = match (col.kind, value) {
        (ColumnKind::Text | ColumnKind::Timestamp, FilterLiteral::Text(text)) => {
            Value::Text(text.clone())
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
            Value::Integer(parsed)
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
            Value::Real(parsed)
        }
        (ColumnKind::AmountCents, FilterLiteral::Number { raw, .. }) => {
            let cents = parse_amount_cents(raw).ok_or_else(|| IdbxError::TypeMismatch {
                column: col.name.clone(),
                expected: "monetary amount (at most 2 decimal places)".to_owned(),
                found: raw.clone(),
            })?;
            Value::Integer(cents)
        }
        (ColumnKind::Boolean, FilterLiteral::Boolean(b)) => match op {
            CompareOp::Eq | CompareOp::Ne => Value::Integer(if *b { 1 } else { 0 }),
            _ => {
                return Err(IdbxError::TypeMismatch {
                    column: col.name.clone(),
                    expected: "= or != for boolean".to_owned(),
                    found: format!("{op:?}"),
                });
            }
        },
        _ => {
            return Err(IdbxError::TypeMismatch {
                column: col.name.clone(),
                expected: col.kind.to_string(),
                found: describe_literal(value),
            });
        }
    };

    params.push(bound);
    let idx = params.len();
    let lhs = if col.kind == ColumnKind::AmountCents {
        format!("idbx_amount_cents({q_col})")
    } else {
        q_col
    };
    Ok(format!("{lhs} {sql_op} ?{idx}"))
}

fn escape_like_literal(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if matches!(ch, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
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

fn write_table_metadata(
    conn: &Connection,
    meta: &DatasetMeta,
    columns: &[ColumnDef],
) -> Result<(), IdbxError> {
    conn.execute(
        "DELETE FROM _idbx_meta_datasets WHERE LOWER(id) = LOWER(?1)",
        [&meta.id],
    )?;
    conn.execute(
        "DELETE FROM _idbx_meta_columns WHERE LOWER(dataset) = LOWER(?1)",
        [&meta.id],
    )?;
    conn.execute(
        "INSERT INTO _idbx_meta_datasets (id, display_name, description) VALUES (?1, ?2, ?3)",
        (&meta.id, &meta.display_name, &meta.description),
    )?;
    let mut stmt = conn.prepare(
        "INSERT INTO _idbx_meta_columns (dataset, col_index, name, kind, nullable, width_hint)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;
    for (idx, col) in columns.iter().enumerate() {
        stmt.execute((
            &meta.id,
            idx as i64,
            &col.name,
            col.kind.to_string(),
            if col.nullable { 1i64 } else { 0i64 },
            f64::from(col.width_hint),
        ))?;
    }
    Ok(())
}

fn sync_external_metadata_if_missing(
    conn: &Connection,
    schema: &DatasetSchema,
) -> Result<(), IdbxError> {
    if load_meta_columns(conn, &schema.dataset)?.is_empty() {
        let meta = DatasetMeta {
            id: schema.dataset.clone(),
            display_name: schema.dataset.clone(),
            description: "SQLite table".to_owned(),
            row_count: 0,
        };
        write_table_metadata(conn, &meta, &schema.columns)?;
    }
    Ok(())
}

fn build_create_table_sql(
    table_name: &str,
    columns: &[ColumnDef],
    auto_id_pk: bool,
) -> String {
    let q_table = quote_ident(table_name);
    let defs: Vec<String> = columns
        .iter()
        .enumerate()
        .map(|(idx, col)| {
            let q_col = quote_ident(&col.name);
            if auto_id_pk
                && idx == 0
                && col.name.eq_ignore_ascii_case("id")
                && col.kind == ColumnKind::Integer
                && !col.nullable
            {
                format!("{q_col} INTEGER PRIMARY KEY")
            } else {
                let sql_type = sqlite_col_type(col.kind);
                if col.nullable {
                    format!("{q_col} {sql_type}")
                } else {
                    format!("{q_col} {sql_type} NOT NULL")
                }
            }
        })
        .collect();
    format!("CREATE TABLE {q_table} ({})", defs.join(", "))
}

fn can_use_id_primary_key(columns: &[ColumnDef], rows: &[Vec<CellValue>]) -> bool {
    let Some(first) = columns.first() else {
        return false;
    };
    if !first.name.eq_ignore_ascii_case("id")
        || first.kind != ColumnKind::Integer
        || first.nullable
    {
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

fn row_matches_free_text(row: &DataRow, needle_lower: &str) -> bool {
    row.cells
        .iter()
        .any(|cell| !cell.is_null() && cell.format_display().to_lowercase().contains(needle_lower))
}

fn query_rows_from_sql(
    conn: &Connection,
    sql: &str,
    params: &[Value],
    columns: &[ColumnDef],
    has_rowid: bool,
) -> Result<Vec<DataRow>, IdbxError> {
    let mut stmt = conn.prepare(sql)?;
    let iter = stmt.query_map(rusqlite::params_from_iter(params.iter()), |row| {
        let row_id = if has_rowid {
            row.get::<_, i64>(0)? as u64
        } else {
            0
        };
        let col_offset = usize::from(has_rowid);
        let mut cells = Vec::with_capacity(columns.len());
        for (idx, col) in columns.iter().enumerate() {
            let vref = row.get_ref(idx + col_offset)?;
            cells.push(value_ref_to_cell(vref, col.kind));
        }
        Ok(DataRow { id: row_id, cells })
    })?;

    let mut result = Vec::new();
    for (idx, item) in iter.enumerate() {
        let mut row = item?;
        if !has_rowid {
            row.id = (idx as u64) + 1;
        }
        result.push(row);
    }
    Ok(result)
}

impl DataSource for SqliteDataSource {
    fn list_datasets(&self) -> Vec<DatasetMeta> {
        let Ok(conn) = self.conn.lock() else {
            return Vec::new();
        };
        let Ok(names) = list_user_table_names(&conn) else {
            return Vec::new();
        };
        let has_meta = meta_table_exists(&conn, "_idbx_meta_datasets");
        let mut out = Vec::with_capacity(names.len());
        for name in names {
            let (display_name, description) = if has_meta {
                conn.query_row(
                    "SELECT display_name, description FROM _idbx_meta_datasets WHERE LOWER(id) = LOWER(?1)",
                    [&name],
                    |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
                )
                .optional()
                .ok()
                .flatten()
                .unwrap_or_else(|| (name.clone(), "SQLite table".to_owned()))
            } else {
                (name.clone(), "SQLite table".to_owned())
            };
            let q = quote_ident(&name);
            let row_count = conn
                .query_row(&format!("SELECT COUNT(*) FROM {q}"), [], |row| {
                    row.get::<_, i64>(0)
                })
                .ok()
                .and_then(|n| usize::try_from(n).ok())
                .unwrap_or(0);
            out.push(DatasetMeta {
                id: name,
                display_name,
                description,
                row_count,
            });
        }
        out
    }

    fn schema(&self, dataset: &str) -> Result<DatasetSchema, IdbxError> {
        let conn = self.lock_conn()?;
        load_schema_with_conn(&conn, dataset)
    }

    fn query(&self, dataset: &str, plan: &QueryPlan) -> Result<QueryResult, IdbxError> {
        let conn = self.lock_conn()?;
        let target_name = plan.dataset.as_deref().unwrap_or(dataset);
        let schema = load_schema_with_conn(&conn, target_name)?;
        let projection_indices = resolve_projection(&schema, plan.select_columns.as_deref())?;

        let mut params = Vec::new();
        let where_clause = match &plan.filter {
            Some(pred) => format!(" WHERE {}", compile_sql_predicate(pred, &schema, &mut params)?),
            None => String::new(),
        };

        let order_clause = match &plan.sort {
            Some(spec) => {
                let idx =
                    schema
                        .column_index(&spec.column)
                        .ok_or_else(|| IdbxError::UnknownColumn {
                            dataset: schema.dataset.clone(),
                            column: spec.column.clone(),
                        })?;
                let col_name = quote_ident(&schema.columns[idx].name);
                let col_expr = if schema.columns[idx].kind == ColumnKind::AmountCents {
                    format!("idbx_amount_cents({col_name})")
                } else {
                    col_name
                };
                let dir = match spec.direction {
                    SortDirection::Asc => "ASC",
                    SortDirection::Desc => "DESC",
                };
                format!(" ORDER BY {col_expr} {dir}")
            }
            None => String::new(),
        };

        let q_table = quote_ident(&schema.dataset);
        let total_rows_i64: i64 =
            conn.query_row(&format!("SELECT COUNT(*) FROM {q_table}"), [], |r| r.get(0))?;
        let total_rows = usize::try_from(total_rows_i64).unwrap_or(0);

        let pragma_cols = read_pragma_table_info(&conn, &schema.dataset)?;
        let rowid_alias = rowid_alias_for_table(&conn, &schema.dataset, &pragma_cols);
        let has_rowid = rowid_alias.is_some();
        let prefix = match rowid_alias {
            Some(alias) => format!("{alias}, "),
            None => String::new(),
        };
        let free_text_lower = plan
            .free_text
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase);

        let projected_cols: Vec<ColumnDef> = projection_indices
            .iter()
            .map(|&idx| schema.columns[idx].clone())
            .collect();

        if let Some(needle) = free_text_lower {
            let all_select: Vec<String> = schema
                .columns
                .iter()
                .map(|c| quote_ident(&c.name))
                .collect();
            let sql = format!(
                "SELECT {prefix}{} FROM {q_table}{where_clause}{order_clause}",
                all_select.join(", ")
            );
            let all_rows = query_rows_from_sql(&conn, &sql, &params, &schema.columns, has_rowid)?;
            let mut filtered: Vec<DataRow> = all_rows
                .into_iter()
                .filter(|r| row_matches_free_text(r, &needle))
                .collect();
            let total_matching = filtered.len();
            if let Some(limit) = plan.limit {
                filtered.truncate(limit);
            }
            let rows = filtered
                .into_iter()
                .map(|r| DataRow {
                    id: r.id,
                    cells: projection_indices
                        .iter()
                        .map(|&idx| r.cells[idx].clone())
                        .collect(),
                })
                .collect();
            return Ok(QueryResult {
                dataset: schema.dataset,
                columns: projected_cols,
                rows,
                total_matching,
                total_rows,
            });
        }

        let total_matching_i64: i64 = conn.query_row(
            &format!("SELECT COUNT(*) FROM {q_table}{where_clause}"),
            rusqlite::params_from_iter(params.iter()),
            |r| r.get(0),
        )?;
        let total_matching = usize::try_from(total_matching_i64).unwrap_or(0);

        let proj_sql = if projected_cols.is_empty() {
            "1".to_owned()
        } else {
            projected_cols
                .iter()
                .map(|c| quote_ident(&c.name))
                .collect::<Vec<String>>()
                .join(", ")
        };
        let limit_clause = match plan.limit {
            Some(limit) => {
                params.push(Value::Integer(limit as i64));
                format!(" LIMIT ?{}", params.len())
            }
            None => String::new(),
        };
        let sql = format!(
            "SELECT {prefix}{proj_sql} FROM {q_table}{where_clause}{order_clause}{limit_clause}"
        );
        let rows = query_rows_from_sql(&conn, &sql, &params, &projected_cols, has_rowid)?;

        Ok(QueryResult {
            dataset: schema.dataset,
            columns: projected_cols,
            rows,
            total_matching,
            total_rows,
        })
    }

    fn summary(&self, dataset: &str) -> Result<DatasetSummary, IdbxError> {
        let conn = self.lock_conn()?;
        let schema = load_schema_with_conn(&conn, dataset)?;
        let q_table = quote_ident(&schema.dataset);
        let row_count_i64: i64 =
            conn.query_row(&format!("SELECT COUNT(*) FROM {q_table}"), [], |r| r.get(0))?;
        let row_count = usize::try_from(row_count_i64).unwrap_or(0);

        let amount_col = schema
            .columns
            .iter()
            .find(|c| c.kind == ColumnKind::AmountCents);

        let (positive_sum, negative_sum) = if let Some(col) = amount_col {
            let q_col = quote_ident(&col.name);
            let mut stmt = conn.prepare(&format!(
                "SELECT {q_col} FROM {q_table} WHERE {q_col} IS NOT NULL"
            ))?;
            let mut rows = stmt.query([])?;
            let mut pos: i64 = 0;
            let mut neg: i64 = 0;
            while let Some(row) = rows.next()? {
                if let CellValue::AmountCents(cents) =
                    value_ref_to_cell(row.get_ref(0)?, ColumnKind::AmountCents)
                {
                    if cents > 0 {
                        pos = pos.saturating_add(cents);
                    } else if cents < 0 {
                        neg = neg.saturating_add(cents);
                    }
                }
            }
            (pos, neg)
        } else {
            (0, 0)
        };

        Ok(DatasetSummary {
            dataset: schema.dataset,
            row_count,
            column_count: schema.columns.len(),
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
        let mut conn = self.lock_conn()?;
        let existing = list_user_table_names(&conn)?;
        if existing.iter().any(|n| n.eq_ignore_ascii_case(name)) {
            return Err(IdbxError::DatasetAlreadyExists(name.to_owned()));
        }

        let tx = conn.transaction()?;
        ensure_meta_tables(&tx)?;
        let ddl = build_create_table_sql(name, columns, true);
        tx.execute_batch(&ddl)?;

        let meta = DatasetMeta {
            id: name.to_owned(),
            display_name: name.to_owned(),
            description: description.to_owned(),
            row_count: 0,
        };
        write_table_metadata(&tx, &meta, columns)?;
        tx.commit()?;
        Ok(())
    }

    fn add_column(&mut self, dataset: &str, column: &ColumnDef) -> Result<(), IdbxError> {
        validate_sql_identifier(&column.name)?;
        let mut conn = self.lock_conn()?;
        let schema = load_schema_with_conn(&conn, dataset)?;
        if schema.column(&column.name).is_some() {
            return Err(IdbxError::ColumnAlreadyExists {
                dataset: schema.dataset,
                column: column.name.clone(),
            });
        }

        let tx = conn.transaction()?;
        ensure_meta_tables(&tx)?;
        sync_external_metadata_if_missing(&tx, &schema)?;

        let q_table = quote_ident(&schema.dataset);
        let q_col = quote_ident(&column.name);
        let sql_type = sqlite_col_type(column.kind);
        let alter_sql = if column.nullable {
            format!("ALTER TABLE {q_table} ADD COLUMN {q_col} {sql_type}")
        } else {
            let fallback_lit = match column.kind {
                ColumnKind::Text | ColumnKind::Timestamp => "''",
                ColumnKind::Float => "0.0",
                ColumnKind::Integer | ColumnKind::AmountCents | ColumnKind::Boolean => "0",
            };
            format!(
                "ALTER TABLE {q_table} ADD COLUMN {q_col} {sql_type} NOT NULL DEFAULT {fallback_lit}"
            )
        };
        tx.execute_batch(&alter_sql)?;

        if !column.nullable && column.kind == ColumnKind::Timestamp {
            let default_ts = CellValue::default_for_column(column);
            tx.execute(
                &format!("UPDATE {q_table} SET {q_col} = ?1"),
                [cell_to_sql_value(&default_ts)],
            )?;
        }

        let col_index = schema.columns.len() as i64;
        tx.execute(
            "INSERT INTO _idbx_meta_columns (dataset, col_index, name, kind, nullable, width_hint)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            (
                &schema.dataset,
                col_index,
                &column.name,
                column.kind.to_string(),
                if column.nullable { 1i64 } else { 0i64 },
                f64::from(column.width_hint),
            ),
        )?;

        tx.commit()?;
        Ok(())
    }

    fn insert_row(&mut self, dataset: &str, cells: &[CellValue]) -> Result<u64, IdbxError> {
        let conn = self.lock_conn()?;
        let schema = load_schema_with_conn(&conn, dataset)?;
        let pragma_cols = read_pragma_table_info(&conn, &schema.dataset)?;
        let pk_count = pragma_cols.iter().filter(|c| c.pk > 0).count();
        let has_rowid = rowid_alias_for_table(&conn, &schema.dataset, &pragma_cols).is_some();
        let pk_col_idx = pragma_cols
            .iter()
            .position(|pc| is_integer_pk_col(pc, pk_count, has_rowid));
        let q_table = quote_ident(&schema.dataset);

        if cells.is_empty() {
            let mut col_names = Vec::new();
            let mut placeholders = Vec::new();
            let mut values = Vec::new();

            for (idx, col) in schema.columns.iter().enumerate() {
                if Some(idx) == pk_col_idx {
                    continue;
                }
                col_names.push(quote_ident(&col.name));
                values.push(cell_to_sql_value(&CellValue::default_for_column(col)));
                placeholders.push(format!("?{}", values.len()));
            }

            if col_names.is_empty() {
                conn.execute(&format!("INSERT INTO {q_table} DEFAULT VALUES"), [])?;
            } else {
                let sql = format!(
                    "INSERT INTO {q_table} ({}) VALUES ({})",
                    col_names.join(", "),
                    placeholders.join(", ")
                );
                conn.execute(&sql, rusqlite::params_from_iter(values.iter()))?;
            }
        } else {
            if cells.len() != schema.columns.len() {
                return Err(IdbxError::TypeMismatch {
                    column: schema.dataset.clone(),
                    expected: format!("{} columns", schema.columns.len()),
                    found: format!("{} cells", cells.len()),
                });
            }
            let mut col_names = Vec::with_capacity(schema.columns.len());
            let mut placeholders = Vec::with_capacity(schema.columns.len());
            let mut values = Vec::with_capacity(schema.columns.len());

            for (idx, (col, cell)) in schema.columns.iter().zip(cells.iter()).enumerate() {
                if Some(idx) == pk_col_idx && cell.is_null() {
                    continue;
                }
                validate_cell_for_column(col, cell)?;
                col_names.push(quote_ident(&col.name));
                values.push(cell_to_sql_value(cell));
                placeholders.push(format!("?{}", values.len()));
            }

            if col_names.is_empty() {
                conn.execute(&format!("INSERT INTO {q_table} DEFAULT VALUES"), [])?;
            } else {
                let sql = format!(
                    "INSERT INTO {q_table} ({}) VALUES ({})",
                    col_names.join(", "),
                    placeholders.join(", ")
                );
                conn.execute(&sql, rusqlite::params_from_iter(values.iter()))?;
            }
        }

        let last_id = conn.last_insert_rowid();
        Ok(last_id as u64)
    }

    fn update_cell(
        &mut self,
        dataset: &str,
        row_id: u64,
        column: &str,
        value: CellValue,
    ) -> Result<(), IdbxError> {
        let conn = self.lock_conn()?;
        let schema = load_schema_with_conn(&conn, dataset)?;
        let col_idx =
            schema
                .column_index(column)
                .ok_or_else(|| IdbxError::UnknownColumn {
                    dataset: schema.dataset.clone(),
                    column: column.to_owned(),
                })?;
        let col = &schema.columns[col_idx];
        validate_cell_for_column(col, &value)?;

        let pragma_cols = read_pragma_table_info(&conn, &schema.dataset)?;
        let Some(rowid_alias) = rowid_alias_for_table(&conn, &schema.dataset, &pragma_cols) else {
            return Err(IdbxError::UnsupportedOperation(format!(
                "table '{}' does not have a SQLite rowid",
                schema.dataset
            )));
        };

        let q_table = quote_ident(&schema.dataset);
        let q_col = quote_ident(&col.name);
        let row_i64 = row_id as i64;
        let changed = conn.execute(
            &format!("UPDATE {q_table} SET {q_col} = ?1 WHERE {rowid_alias} = ?2"),
            (cell_to_sql_value(&value), row_i64),
        )?;
        if changed == 0 {
            return Err(IdbxError::UnknownRow {
                dataset: schema.dataset,
                row_id,
            });
        }
        Ok(())
    }

    fn delete_rows(&mut self, dataset: &str, row_ids: &[u64]) -> Result<usize, IdbxError> {
        let mut conn = self.lock_conn()?;
        let table_name = resolve_table_name(&conn, dataset)?;
        if row_ids.is_empty() {
            return Ok(0);
        }
        let pragma_cols = read_pragma_table_info(&conn, &table_name)?;
        let Some(rowid_alias) = rowid_alias_for_table(&conn, &table_name, &pragma_cols) else {
            return Err(IdbxError::UnsupportedOperation(format!(
                "table '{table_name}' does not have a SQLite rowid"
            )));
        };

        let q_table = quote_ident(&table_name);
        let tx = conn.transaction()?;
        let mut total_deleted = 0usize;
        {
            let mut stmt =
                tx.prepare(&format!("DELETE FROM {q_table} WHERE {rowid_alias} = ?1"))?;
            for &id in row_ids {
                total_deleted += stmt.execute([id as i64])?;
            }
        }
        tx.commit()?;
        Ok(total_deleted)
    }

    fn replace_or_import_table(
        &mut self,
        meta: DatasetMeta,
        schema: DatasetSchema,
        rows: Vec<Vec<CellValue>>,
    ) -> Result<(), IdbxError> {
        if meta.id != schema.dataset {
            return Err(IdbxError::ImportError(format!(
                "dataset id '{}' does not match schema dataset '{}'",
                meta.id, schema.dataset
            )));
        }
        validate_sql_identifier(&meta.id)?;
        validate_columns_unique(&schema.dataset, &schema.columns)?;
        for row_cells in &rows {
            if row_cells.len() != schema.columns.len() {
                return Err(IdbxError::TypeMismatch {
                    column: schema.dataset.clone(),
                    expected: format!("{} columns", schema.columns.len()),
                    found: format!("{} cells", row_cells.len()),
                });
            }
            for (col, cell) in schema.columns.iter().zip(row_cells.iter()) {
                validate_cell_for_column(col, cell)?;
            }
        }

        let mut conn = self.lock_conn()?;
        let existing_match = list_user_table_names(&conn)?
            .into_iter()
            .find(|n| n.eq_ignore_ascii_case(&meta.id));

        let tx = conn.transaction()?;
        ensure_meta_tables(&tx)?;

        if let Some(old_name) = existing_match {
            let q_old = quote_ident(&old_name);
            tx.execute_batch(&format!("DROP TABLE IF EXISTS {q_old}"))?;
        }
        let q_new = quote_ident(&meta.id);
        tx.execute_batch(&format!("DROP TABLE IF EXISTS {q_new}"))?;

        let auto_id_pk = can_use_id_primary_key(&schema.columns, &rows);
        let ddl = build_create_table_sql(&meta.id, &schema.columns, auto_id_pk);
        tx.execute_batch(&ddl)?;

        let col_names: Vec<String> = schema
            .columns
            .iter()
            .map(|c| quote_ident(&c.name))
            .collect();
        let placeholders: Vec<String> = (1..=schema.columns.len())
            .map(|i| format!("?{i}"))
            .collect();
        let insert_sql = format!(
            "INSERT INTO {q_new} ({}) VALUES ({})",
            col_names.join(", "),
            placeholders.join(", ")
        );
        {
            let mut stmt = tx.prepare(&insert_sql)?;
            for row_cells in &rows {
                let values: Vec<Value> = row_cells.iter().map(cell_to_sql_value).collect();
                stmt.execute(rusqlite::params_from_iter(values.iter()))?;
            }
        }

        write_table_metadata(&tx, &meta, &schema.columns)?;
        tx.commit()?;
        Ok(())
    }
}

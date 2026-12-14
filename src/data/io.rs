use std::collections::{BTreeSet, HashSet};
use std::fs::File;
use std::io::{Cursor, Read};
use std::path::Path;

use serde_json::Value as JsonValue;

use crate::data::model::{
    CellValue, ColumnDef, ColumnKind, DatasetMeta, DatasetSchema, QueryResult, is_valid_timestamp,
    parse_amount_cents, validate_sql_identifier,
};
use crate::error::IdbxError;

#[derive(Debug, Clone, PartialEq)]
pub struct ImportedTable {
    pub meta: DatasetMeta,
    pub schema: DatasetSchema,
    pub rows: Vec<Vec<CellValue>>,
}

pub fn table_name_from_path(path: &Path) -> String {
    let raw = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("imported_table");
    sanitize_identifier(raw, "t_", "imported_table")
}

pub fn unique_dataset_name(base: &str, existing: &[DatasetMeta]) -> String {
    let clean_base = sanitize_identifier(base, "t_", "imported_table");
    if !existing
        .iter()
        .any(|d| d.id.eq_ignore_ascii_case(&clean_base))
    {
        return clean_base;
    }

    let mut suffix_num = 2usize;
    loop {
        let suffix = format!("_{suffix_num}");
        let max_prefix = 64usize.saturating_sub(suffix.len());
        let prefix: String = clean_base.chars().take(max_prefix).collect();
        let candidate = format!("{prefix}{suffix}");
        if !existing
            .iter()
            .any(|d| d.id.eq_ignore_ascii_case(&candidate))
        {
            return candidate;
        }
        suffix_num += 1;
    }
}

pub fn sanitize_column_names(raw_headers: &[String]) -> Vec<String> {
    let mut seen = HashSet::with_capacity(raw_headers.len());
    let mut out = Vec::with_capacity(raw_headers.len());

    for (idx, raw) in raw_headers.iter().enumerate() {
        let fallback = format!("col_{}", idx + 1);
        let base = sanitize_identifier(raw, "c_", &fallback);
        let mut candidate = base.clone();
        let mut suffix_num = 2usize;
        while seen.contains(&candidate.to_ascii_lowercase()) {
            let suffix = format!("_{suffix_num}");
            let max_prefix = 64usize.saturating_sub(suffix.len());
            let prefix: String = base.chars().take(max_prefix).collect();
            candidate = format!("{prefix}{suffix}");
            suffix_num += 1;
        }
        seen.insert(candidate.to_ascii_lowercase());
        out.push(candidate);
    }

    out
}

fn sanitize_identifier(raw: &str, digit_prefix: &str, fallback: &str) -> String {
    let mut cleaned = String::new();
    let mut last_was_underscore = false;

    for ch in raw.trim_start_matches('\u{FEFF}').trim().chars() {
        if ch.is_ascii_alphanumeric() {
            cleaned.push(ch);
            last_was_underscore = false;
        } else if (!last_was_underscore && !cleaned.is_empty())
            || (ch == '_' && cleaned.is_empty())
        {
            cleaned.push('_');
            last_was_underscore = true;
        }
    }

    while cleaned.ends_with('_') && cleaned.len() > 1 {
        cleaned.pop();
    }

    if cleaned.is_empty() || cleaned == "_" {
        cleaned = fallback.to_owned();
    }

    if let Some(first) = cleaned.as_bytes().first()
        && first.is_ascii_digit()
    {
        cleaned = format!("{digit_prefix}{cleaned}");
    }

    let lower = cleaned.to_ascii_lowercase();
    if lower.starts_with("sqlite_") || lower.starts_with("_idbx_meta_") {
        cleaned = format!("{digit_prefix}{cleaned}");
    }

    if cleaned.len() > 64 {
        cleaned.truncate(64);
    }

    if validate_sql_identifier(&cleaned).is_err() {
        return fallback.to_owned();
    }

    cleaned
}

fn open_csv_without_bom(path: &Path) -> Result<Box<dyn Read>, IdbxError> {
    let mut file = File::open(path).map_err(|source| IdbxError::FileIo {
        path: path.to_path_buf(),
        source,
    })?;
    let mut prefix = Vec::with_capacity(3);
    let mut buf = [0u8; 3];
    while prefix.len() < 3 {
        let n = file.read(&mut buf[..3 - prefix.len()]).map_err(|source| IdbxError::FileIo {
            path: path.to_path_buf(),
            source,
        })?;
        if n == 0 {
            break;
        }
        prefix.extend_from_slice(&buf[..n]);
    }
    if prefix == [0xEF, 0xBB, 0xBF] {
        Ok(Box::new(file))
    } else {
        Ok(Box::new(Cursor::new(prefix).chain(file)))
    }
}

pub fn import_csv_file(path: &Path, existing: &[DatasetMeta]) -> Result<ImportedTable, IdbxError> {
    let stream = open_csv_without_bom(path)?;
    let mut reader = csv::ReaderBuilder::new().has_headers(true).from_reader(stream);

    let headers_rec = reader.headers()?.clone();
    if headers_rec.is_empty() {
        return Err(IdbxError::ImportError(
            "CSV file has no header columns".to_owned(),
        ));
    }

    let raw_headers: Vec<String> = headers_rec.iter().map(ToOwned::to_owned).collect();

    let mut raw_rows: Vec<Vec<String>> = Vec::new();
    for rec_res in reader.records() {
        let rec = rec_res?;
        let row: Vec<String> = (0..raw_headers.len())
            .map(|i| rec.get(i).unwrap_or("").to_owned())
            .collect();
        raw_rows.push(row);
    }

    if raw_rows.is_empty()
        && raw_headers
            .iter()
            .all(|h| h.trim_start_matches('\u{FEFF}').trim().is_empty())
    {
        return Err(IdbxError::ImportError(
            "CSV file has no header columns".to_owned(),
        ));
    }

    let col_names = sanitize_column_names(&raw_headers);

    let mut columns = Vec::with_capacity(col_names.len());
    for (col_idx, name) in col_names.iter().enumerate() {
        let (kind, nullable) = infer_csv_column(&raw_rows, col_idx);
        columns.push(ColumnDef::new(name.clone(), kind).with_nullable(nullable));
    }

    let mut parsed_rows = Vec::with_capacity(raw_rows.len());
    for raw_row in &raw_rows {
        let mut cells = Vec::with_capacity(columns.len());
        for (col, raw_cell) in columns.iter().zip(raw_row.iter()) {
            cells.push(CellValue::parse_for_column(col, raw_cell)?);
        }
        parsed_rows.push(cells);
    }

    let base_name = table_name_from_path(path);
    let dataset_id = unique_dataset_name(&base_name, existing);
    let file_label = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("csv file");

    let meta = DatasetMeta {
        id: dataset_id.clone(),
        display_name: dataset_id.clone(),
        description: format!("Imported from {file_label}"),
        row_count: parsed_rows.len(),
    };
    let schema = DatasetSchema {
        dataset: dataset_id,
        columns,
    };

    Ok(ImportedTable {
        meta,
        schema,
        rows: parsed_rows,
    })
}

fn infer_csv_column(rows: &[Vec<String>], col_idx: usize) -> (ColumnKind, bool) {
    let mut nullable = false;
    let mut non_null = Vec::new();

    for row in rows {
        let raw = row.get(col_idx).map_or("", String::as_str).trim();
        if raw.is_empty() || raw.eq_ignore_ascii_case("null") {
            nullable = true;
        } else {
            non_null.push(raw);
        }
    }

    if non_null.is_empty() {
        return (ColumnKind::Text, true);
    }

    if non_null
        .iter()
        .all(|v| v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("false"))
    {
        return (ColumnKind::Boolean, nullable);
    }

    if non_null.iter().all(|v| v.parse::<i64>().is_ok()) {
        return (ColumnKind::Integer, nullable);
    }

    let has_currency_symbol = non_null.iter().any(|v| v.contains('$'));
    if has_currency_symbol && non_null.iter().all(|v| parse_amount_cents(v).is_some()) {
        return (ColumnKind::AmountCents, nullable);
    }

    if non_null
        .iter()
        .all(|v| v.parse::<f64>().ok().is_some_and(f64::is_finite))
    {
        return (ColumnKind::Float, nullable);
    }

    if non_null.iter().all(|v| is_valid_timestamp(v)) {
        return (ColumnKind::Timestamp, nullable);
    }

    (ColumnKind::Text, nullable)
}

pub fn import_json_file(path: &Path, existing: &[DatasetMeta]) -> Result<ImportedTable, IdbxError> {
    let content = std::fs::read_to_string(path).map_err(|source| IdbxError::FileIo {
        path: path.to_path_buf(),
        source,
    })?;
    let content = content.strip_prefix('\u{FEFF}').unwrap_or(&content);

    if let Ok(qr) = serde_json::from_str::<QueryResult>(content)
        && !qr.columns.is_empty()
    {
        return import_from_query_result(path, qr, existing);
    }

    let parsed: JsonValue = serde_json::from_str(content)
        .map_err(|err| IdbxError::ImportError(format!("invalid JSON: {err}")))?;

    let Some(items) = parsed.as_array() else {
        return Err(IdbxError::ImportError(
            "JSON root must be an array of objects or an IDBX QueryResult object".to_owned(),
        ));
    };

    if items.is_empty() {
        return Err(IdbxError::ImportError(
            "JSON array contains no records".to_owned(),
        ));
    }

    let mut raw_keys: Vec<String> = Vec::new();
    let mut seen_keys = HashSet::new();
    for (idx, item) in items.iter().enumerate() {
        let Some(obj) = item.as_object() else {
            return Err(IdbxError::ImportError(format!(
                "JSON element at index {idx} is not an object"
            )));
        };
        for key in obj.keys() {
            if seen_keys.insert(key.clone()) {
                raw_keys.push(key.clone());
            }
        }
    }

    if raw_keys.is_empty() {
        return Err(IdbxError::ImportError(
            "JSON objects contain no fields".to_owned(),
        ));
    }

    let col_names = sanitize_column_names(&raw_keys);
    let mut columns = Vec::with_capacity(raw_keys.len());
    for (key, clean_name) in raw_keys.iter().zip(col_names.iter()) {
        let (kind, nullable) = infer_json_column(items, key);
        columns.push(ColumnDef::new(clean_name.clone(), kind).with_nullable(nullable));
    }

    let mut rows = Vec::with_capacity(items.len());
    for item in items {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let mut cells = Vec::with_capacity(columns.len());
        for (key, col) in raw_keys.iter().zip(columns.iter()) {
            let val = obj.get(key).unwrap_or(&JsonValue::Null);
            cells.push(json_value_to_cell(val, col)?);
        }
        rows.push(cells);
    }

    let base_name = table_name_from_path(path);
    let dataset_id = unique_dataset_name(&base_name, existing);
    let file_label = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("json file");

    let meta = DatasetMeta {
        id: dataset_id.clone(),
        display_name: dataset_id.clone(),
        description: format!("Imported from {file_label}"),
        row_count: rows.len(),
    };
    let schema = DatasetSchema {
        dataset: dataset_id,
        columns,
    };

    Ok(ImportedTable { meta, schema, rows })
}

fn import_from_query_result(
    path: &Path,
    qr: QueryResult,
    existing: &[DatasetMeta],
) -> Result<ImportedTable, IdbxError> {
    let raw_col_names: Vec<String> = qr.columns.iter().map(|c| c.name.clone()).collect();
    let clean_names = sanitize_column_names(&raw_col_names);

    let mut columns: Vec<ColumnDef> = qr
        .columns
        .iter()
        .zip(clean_names)
        .map(|(c, clean)| {
            ColumnDef::new(clean, c.kind)
                .with_nullable(c.nullable)
                .with_width_hint(c.width_hint)
        })
        .collect();

    let mut rows = Vec::with_capacity(qr.rows.len());
    for row in &qr.rows {
        if row.cells.len() != columns.len() {
            return Err(IdbxError::ImportError(format!(
                "QueryResult row {} has {} cells, expected {}",
                row.id,
                row.cells.len(),
                columns.len()
            )));
        }
        for (col, cell) in columns.iter_mut().zip(row.cells.iter()) {
            match (col.kind, cell) {
                (_, CellValue::Null) => {
                    col.nullable = true;
                }
                (ColumnKind::Text, CellValue::Text(_))
                | (ColumnKind::Integer, CellValue::Integer(_))
                | (ColumnKind::AmountCents, CellValue::AmountCents(_))
                | (ColumnKind::Boolean, CellValue::Boolean(_)) => {}
                (ColumnKind::Float, CellValue::Float(f)) if f.is_finite() => {}
                (ColumnKind::Timestamp, CellValue::Timestamp(ts)) if !ts.trim().is_empty() => {}
                _ => {
                    return Err(IdbxError::ImportError(format!(
                        "QueryResult row {} has invalid value for column '{}' ({})",
                        row.id, col.name, col.kind
                    )));
                }
            }
        }
        rows.push(row.cells.clone());
    }

    let fallback_name = table_name_from_path(path);
    let raw_ds = if qr.dataset.trim().is_empty() {
        fallback_name.as_str()
    } else {
        qr.dataset.as_str()
    };
    let dataset_id = unique_dataset_name(raw_ds, existing);
    let file_label = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("json file");

    let meta = DatasetMeta {
        id: dataset_id.clone(),
        display_name: dataset_id.clone(),
        description: format!("Imported from {file_label}"),
        row_count: rows.len(),
    };
    let schema = DatasetSchema {
        dataset: dataset_id,
        columns,
    };

    Ok(ImportedTable { meta, schema, rows })
}

fn infer_json_column(items: &[JsonValue], key: &str) -> (ColumnKind, bool) {
    let mut nullable = false;
    let mut non_null = Vec::new();

    for item in items {
        let val = item
            .as_object()
            .and_then(|obj| obj.get(key))
            .unwrap_or(&JsonValue::Null);
        if val.is_null() {
            nullable = true;
        } else {
            non_null.push(val);
        }
    }

    if non_null.is_empty() {
        return (ColumnKind::Text, true);
    }

    if non_null.iter().all(|v| v.is_boolean()) {
        return (ColumnKind::Boolean, nullable);
    }

    if non_null
        .iter()
        .all(|v| v.as_i64().is_some())
    {
        return (ColumnKind::Integer, nullable);
    }

    if non_null
        .iter()
        .all(|v| v.as_f64().is_some_and(f64::is_finite))
    {
        return (ColumnKind::Float, nullable);
    }

    if non_null.iter().all(|v| v.is_string()) {
        let strings: Vec<&str> = non_null.iter().filter_map(|v| v.as_str()).collect();
        let any_non_empty = strings.iter().any(|s| !s.trim().is_empty());
        let has_currency = strings.iter().any(|s| s.contains('$'));
        if any_non_empty
            && has_currency
            && strings
                .iter()
                .all(|s| s.trim().is_empty() || parse_amount_cents(s).is_some())
        {
            let has_empty = strings.iter().any(|s| s.trim().is_empty());
            return (ColumnKind::AmountCents, nullable || has_empty);
        }
        if strings.iter().all(|s| is_valid_timestamp(s)) {
            return (ColumnKind::Timestamp, nullable);
        }
        return (ColumnKind::Text, nullable);
    }

    (ColumnKind::Text, nullable)
}

fn json_value_to_cell(val: &JsonValue, col: &ColumnDef) -> Result<CellValue, IdbxError> {
    if val.is_null() {
        return Ok(CellValue::Null);
    }
    match col.kind {
        ColumnKind::Boolean => Ok(CellValue::Boolean(val.as_bool().unwrap_or(false))),
        ColumnKind::Integer => Ok(CellValue::Integer(val.as_i64().unwrap_or(0))),
        ColumnKind::Float => Ok(CellValue::Float(val.as_f64().unwrap_or(0.0))),
        ColumnKind::AmountCents => {
            let raw = val.as_str().unwrap_or("");
            if raw.trim().is_empty() {
                Ok(CellValue::Null)
            } else {
                CellValue::parse_for_column(col, raw)
            }
        }
        ColumnKind::Timestamp => {
            let raw = val.as_str().unwrap_or("");
            CellValue::parse_for_column(col, raw)
        }
        ColumnKind::Text => {
            let s = match val {
                JsonValue::String(text) => text.clone(),
                JsonValue::Number(num) => num.to_string(),
                JsonValue::Bool(b) => b.to_string(),
                other => other.to_string(),
            };
            Ok(CellValue::Text(s))
        }
    }
}

fn rows_for_export<'a>(
    result: &'a QueryResult,
    selected_rows: &BTreeSet<u64>,
) -> Vec<&'a crate::data::model::DataRow> {
    let selected: Vec<_> = result
        .rows
        .iter()
        .filter(|r| selected_rows.contains(&r.id))
        .collect();
    if selected.is_empty() {
        result.rows.iter().collect()
    } else {
        selected
    }
}

pub fn export_csv_to_path(
    result: &QueryResult,
    selected_rows: &BTreeSet<u64>,
    path: &Path,
) -> Result<usize, IdbxError> {
    let file = File::create(path).map_err(|source| IdbxError::FileIo {
        path: path.to_path_buf(),
        source,
    })?;
    let mut writer = csv::WriterBuilder::new().from_writer(file);

    let headers: Vec<&str> = result.columns.iter().map(|c| c.name.as_str()).collect();
    writer.write_record(headers)?;

    let export_rows = rows_for_export(result, selected_rows);
    let count = export_rows.len();
    for row in export_rows {
        let fields: Vec<String> = row.cells.iter().map(CellValue::format_csv_string).collect();
        writer.write_record(&fields)?;
    }

    writer.flush().map_err(|source| IdbxError::FileIo {
        path: path.to_path_buf(),
        source,
    })?;

    Ok(count)
}

pub fn export_json_to_path(
    result: &QueryResult,
    selected_rows: &BTreeSet<u64>,
    path: &Path,
) -> Result<usize, IdbxError> {
    let export_rows: Vec<_> = rows_for_export(result, selected_rows)
        .into_iter()
        .cloned()
        .collect();
    let count = export_rows.len();

    let payload = QueryResult {
        dataset: result.dataset.clone(),
        columns: result.columns.clone(),
        rows: export_rows,
        total_matching: result.total_matching,
        total_rows: result.total_rows,
    };

    let json = serde_json::to_string_pretty(&payload)?;
    std::fs::write(path, json).map_err(|source| IdbxError::FileIo {
        path: path.to_path_buf(),
        source,
    })?;

    Ok(count)
}

use std::cmp::Ordering;
use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::error::IdbxError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ColumnKind {
    Text,
    Integer,
    Float,
    AmountCents,
    Boolean,
    Timestamp,
}

impl ColumnKind {
    pub const ALL: [Self; 6] = [
        Self::Text,
        Self::Integer,
        Self::Float,
        Self::AmountCents,
        Self::Boolean,
        Self::Timestamp,
    ];

    pub fn from_meta_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "text" | "varchar" | "string" => Some(Self::Text),
            "integer" | "int" => Some(Self::Integer),
            "float" | "real" | "double" => Some(Self::Float),
            "amount" | "amount_cents" | "amountcents" | "currency" => Some(Self::AmountCents),
            "boolean" | "bool" => Some(Self::Boolean),
            "timestamp" | "datetime" => Some(Self::Timestamp),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::Integer => "Integer",
            Self::Float => "Float",
            Self::AmountCents => "Amount ($)",
            Self::Boolean => "Boolean",
            Self::Timestamp => "Timestamp",
        }
    }

    pub fn default_width(self) -> f32 {
        match self {
            Self::Text => 180.0,
            Self::Integer => 96.0,
            Self::Float => 104.0,
            Self::AmountCents => 136.0,
            Self::Boolean => 88.0,
            Self::Timestamp => 168.0,
        }
    }
}

impl fmt::Display for ColumnKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Text => "text",
            Self::Integer => "integer",
            Self::Float => "float",
            Self::AmountCents => "amount",
            Self::Boolean => "boolean",
            Self::Timestamp => "timestamp",
        };
        f.write_str(label)
    }
}

pub fn validate_sql_identifier(name: &str) -> Result<(), IdbxError> {
    if name.is_empty() {
        return Err(IdbxError::InvalidIdentifier {
            name: name.to_owned(),
            message: "identifier must not be empty".to_owned(),
        });
    }
    if name.len() > 64 {
        return Err(IdbxError::InvalidIdentifier {
            name: name.to_owned(),
            message: "identifier must be at most 64 characters".to_owned(),
        });
    }
    let bytes = name.as_bytes();
    if !(bytes[0].is_ascii_alphabetic() || bytes[0] == b'_') {
        return Err(IdbxError::InvalidIdentifier {
            name: name.to_owned(),
            message: "identifier must start with an ASCII letter or '_'".to_owned(),
        });
    }
    if !bytes[1..]
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || *b == b'_')
    {
        return Err(IdbxError::InvalidIdentifier {
            name: name.to_owned(),
            message: "identifier may only contain ASCII letters, digits, and '_'".to_owned(),
        });
    }
    let lower = name.to_ascii_lowercase();
    if lower.starts_with("sqlite_") || lower.starts_with("_idbx_meta_") {
        return Err(IdbxError::InvalidIdentifier {
            name: name.to_owned(),
            message: "reserved internal identifier prefix".to_owned(),
        });
    }
    Ok(())
}

pub fn parse_amount_cents(raw: &str) -> Option<i64> {
    let mut s = raw.trim();
    if s.is_empty() {
        return None;
    }

    let mut sign: i128 = 1;
    let mut saw_sign = false;
    if let Some(rest) = s.strip_prefix('-') {
        sign = -1;
        saw_sign = true;
        s = rest.trim_start();
    } else if let Some(rest) = s.strip_prefix('+') {
        saw_sign = true;
        s = rest.trim_start();
    }

    if let Some(rest) = s.strip_prefix('$') {
        s = rest.trim_start();
        if !saw_sign {
            if let Some(after) = s.strip_prefix('-') {
                sign = -1;
                s = after.trim_start();
            } else if let Some(after) = s.strip_prefix('+') {
                s = after.trim_start();
            }
        }
    }

    if s.is_empty() {
        return None;
    }

    let (d_str, c_str) = match s.split_once('.') {
        Some((d, c)) => {
            if c.contains('.')
                || c.is_empty()
                || c.len() > 2
                || !c.bytes().all(|b| b.is_ascii_digit())
            {
                return None;
            }
            (d, Some(c))
        }
        None => (s, None),
    };

    if d_str.starts_with(',') || d_str.ends_with(',') || d_str.contains(",,") {
        return None;
    }
    if !d_str.bytes().all(|b| b.is_ascii_digit() || b == b',') {
        return None;
    }
    let clean_dollars: String = d_str.chars().filter(|c| *c != ',').collect();
    if clean_dollars.is_empty() && c_str.is_none() {
        return None;
    }

    let dollars: i128 = if clean_dollars.is_empty() {
        0
    } else {
        clean_dollars.parse::<i128>().ok()?
    };

    let cents: i128 = match c_str {
        None => 0,
        Some(c) if c.len() == 1 => c.parse::<i128>().ok()? * 10,
        Some(c) => c.parse::<i128>().ok()?,
    };

    let total = sign.checked_mul(dollars.checked_mul(100)?.checked_add(cents)?)?;
    i64::try_from(total).ok()
}

pub fn is_valid_timestamp(raw: &str) -> bool {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() != 19 {
        return false;
    }
    if bytes[4] != b'-'
        || bytes[7] != b'-'
        || (bytes[10] != b' ' && bytes[10] != b'T')
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return false;
    }
    let digit_indices = [0, 1, 2, 3, 5, 6, 8, 9, 11, 12, 14, 15, 17, 18];
    if !digit_indices.iter().all(|&i| bytes[i].is_ascii_digit()) {
        return false;
    }
    let Ok(year) = trimmed[0..4].parse::<i32>() else {
        return false;
    };
    let Ok(month) = trimmed[5..7].parse::<u32>() else {
        return false;
    };
    let Ok(day) = trimmed[8..10].parse::<u32>() else {
        return false;
    };
    let Ok(hour) = trimmed[11..13].parse::<u32>() else {
        return false;
    };
    let Ok(minute) = trimmed[14..16].parse::<u32>() else {
        return false;
    };
    let Ok(second) = trimmed[17..19].parse::<u32>() else {
        return false;
    };
    if !(1..=12).contains(&month) || hour > 23 || minute > 59 || second > 59 {
        return false;
    }
    let max_day = days_in_month(year, month);
    (1..=max_day).contains(&day)
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
            if leap { 29 } else { 28 }
        }
        _ => 0,
    }
}

fn current_utc_timestamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0_i64, |d| d.as_secs() as i64);
    let days = secs.div_euclid(86_400);
    let day_secs = secs.rem_euclid(86_400);
    let hour = day_secs / 3_600;
    let minute = (day_secs % 3_600) / 60;
    let second = day_secs % 60;
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}")
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CellValue {
    Text(String),
    Integer(i64),
    Float(f64),
    AmountCents(i64),
    Boolean(bool),
    Timestamp(String),
    Null,
}

impl CellValue {
    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    pub fn kind(&self) -> Option<ColumnKind> {
        match self {
            Self::Text(_) => Some(ColumnKind::Text),
            Self::Integer(_) => Some(ColumnKind::Integer),
            Self::Float(_) => Some(ColumnKind::Float),
            Self::AmountCents(_) => Some(ColumnKind::AmountCents),
            Self::Boolean(_) => Some(ColumnKind::Boolean),
            Self::Timestamp(_) => Some(ColumnKind::Timestamp),
            Self::Null => None,
        }
    }

    pub fn format_display(&self) -> String {
        match self {
            Self::Text(value) | Self::Timestamp(value) => value.clone(),
            Self::Integer(value) => value.to_string(),
            Self::Float(value) => format_float(*value),
            Self::AmountCents(cents) => format_amount_cents(*cents),
            Self::Boolean(value) => {
                if *value {
                    "true".to_owned()
                } else {
                    "false".to_owned()
                }
            }
            Self::Null => "NULL".to_owned(),
        }
    }

    pub fn format_edit_string(&self) -> String {
        match self {
            Self::Null => String::new(),
            Self::AmountCents(cents) => format_amount_cents_plain(*cents),
            _ => self.format_display(),
        }
    }

    pub fn format_csv_string(&self) -> String {
        match self {
            Self::Null => String::new(),
            _ => self.format_display(),
        }
    }

    pub fn parse_for_column(col: &ColumnDef, raw: &str) -> Result<Self, IdbxError> {
        let trimmed = raw.trim();
        if trimmed.eq_ignore_ascii_case("null") {
            if col.nullable {
                return Ok(Self::Null);
            }
            return Err(IdbxError::TypeMismatch {
                column: col.name.clone(),
                expected: col.kind.to_string(),
                found: "null".to_owned(),
            });
        }

        if trimmed.is_empty() {
            if col.nullable {
                return Ok(Self::Null);
            }
            if col.kind == ColumnKind::Text {
                return Ok(Self::Text(String::new()));
            }
            return Err(IdbxError::TypeMismatch {
                column: col.name.clone(),
                expected: col.kind.to_string(),
                found: "empty".to_owned(),
            });
        }

        match col.kind {
            ColumnKind::Text => Ok(Self::Text(raw.to_owned())),
            ColumnKind::Integer => trimmed
                .parse::<i64>()
                .map(Self::Integer)
                .map_err(|_| IdbxError::TypeMismatch {
                    column: col.name.clone(),
                    expected: "integer".to_owned(),
                    found: trimmed.to_owned(),
                }),
            ColumnKind::Float => trimmed
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .map(Self::Float)
                .ok_or_else(|| IdbxError::TypeMismatch {
                    column: col.name.clone(),
                    expected: "float".to_owned(),
                    found: trimmed.to_owned(),
                }),
            ColumnKind::AmountCents => parse_amount_cents(trimmed)
                .map(Self::AmountCents)
                .ok_or_else(|| IdbxError::TypeMismatch {
                    column: col.name.clone(),
                    expected: "monetary amount (at most 2 decimal places)".to_owned(),
                    found: trimmed.to_owned(),
                }),
            ColumnKind::Boolean => match trimmed.to_ascii_lowercase().as_str() {
                "true" | "1" | "yes" => Ok(Self::Boolean(true)),
                "false" | "0" | "no" => Ok(Self::Boolean(false)),
                _ => Err(IdbxError::TypeMismatch {
                    column: col.name.clone(),
                    expected: "boolean (true/false)".to_owned(),
                    found: trimmed.to_owned(),
                }),
            },
            ColumnKind::Timestamp => {
                if is_valid_timestamp(trimmed) {
                    Ok(Self::Timestamp(trimmed.to_owned()))
                } else {
                    Err(IdbxError::TypeMismatch {
                        column: col.name.clone(),
                        expected: "timestamp (YYYY-MM-DD HH:MM:SS)".to_owned(),
                        found: trimmed.to_owned(),
                    })
                }
            }
        }
    }

    pub fn default_for_column(col: &ColumnDef) -> Self {
        if col.nullable {
            return Self::Null;
        }
        match col.kind {
            ColumnKind::Text => Self::Text(String::new()),
            ColumnKind::Integer => Self::Integer(0),
            ColumnKind::Float => Self::Float(0.0),
            ColumnKind::AmountCents => Self::AmountCents(0),
            ColumnKind::Boolean => Self::Boolean(false),
            ColumnKind::Timestamp => Self::Timestamp(current_utc_timestamp()),
        }
    }

    pub fn is_positive_amount(&self) -> Option<bool> {
        match self {
            Self::AmountCents(cents) if *cents > 0 => Some(true),
            Self::AmountCents(cents) if *cents < 0 => Some(false),
            _ => None,
        }
    }

    pub fn cmp_typed(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Null, Self::Null) => Ordering::Equal,
            (Self::Null, _) => Ordering::Less,
            (_, Self::Null) => Ordering::Greater,
            (Self::Integer(a), Self::Integer(b)) => a.cmp(b),
            (Self::AmountCents(a), Self::AmountCents(b)) => a.cmp(b),
            (Self::Float(a), Self::Float(b)) => a.total_cmp(b),
            (Self::Integer(a), Self::Float(b)) => (*a as f64).total_cmp(b),
            (Self::Float(a), Self::Integer(b)) => a.total_cmp(&(*b as f64)),
            (Self::Boolean(a), Self::Boolean(b)) => a.cmp(b),
            (Self::Text(a), Self::Text(b)) => a.cmp(b),
            (Self::Timestamp(a), Self::Timestamp(b)) => a.cmp(b),
            _ => self.format_display().cmp(&other.format_display()),
        }
    }
}

fn format_float(value: f64) -> String {
    let normalized = if value == 0.0 { 0.0 } else { value };
    format!("{normalized}")
}

fn format_amount_cents_plain(cents: i64) -> String {
    let abs_cents = cents.unsigned_abs();
    let whole = abs_cents / 100;
    let frac = abs_cents % 100;
    if cents < 0 {
        format!("-{whole}.{frac:02}")
    } else {
        format!("{whole}.{frac:02}")
    }
}

fn format_amount_cents(cents: i64) -> String {
    let abs_cents = cents.unsigned_abs();
    let whole = abs_cents / 100;
    let frac = abs_cents % 100;
    let grouped = format_u64_grouped(whole);
    if cents > 0 {
        format!("+${grouped}.{frac:02}")
    } else if cents < 0 {
        format!("-${grouped}.{frac:02}")
    } else {
        format!("${grouped}.{frac:02}")
    }
}

fn format_u64_grouped(value: u64) -> String {
    let digits = value.to_string();
    let len = digits.len();
    if len <= 3 {
        return digits;
    }
    let mut out = String::with_capacity(len + (len - 1) / 3);
    for (idx, ch) in digits.chars().enumerate() {
        if idx > 0 && (len - idx).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColumnDef {
    pub name: String,
    pub kind: ColumnKind,
    pub nullable: bool,
    pub width_hint: f32,
}

impl ColumnDef {
    pub fn new(name: impl Into<String>, kind: ColumnKind) -> Self {
        Self {
            name: name.into(),
            kind,
            nullable: false,
            width_hint: kind.default_width(),
        }
    }

    pub fn with_nullable(mut self, nullable: bool) -> Self {
        self.nullable = nullable;
        self
    }

    pub fn with_width_hint(mut self, width_hint: f32) -> Self {
        self.width_hint = width_hint;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatasetMeta {
    pub id: String,
    pub display_name: String,
    pub description: String,
    pub row_count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DatasetSchema {
    pub dataset: String,
    pub columns: Vec<ColumnDef>,
}

impl DatasetSchema {
    pub fn column_index(&self, name: &str) -> Option<usize> {
        if let Some(idx) = self.columns.iter().position(|col| col.name == name) {
            return Some(idx);
        }
        self.columns
            .iter()
            .position(|col| col.name.eq_ignore_ascii_case(name))
    }

    pub fn column(&self, name: &str) -> Option<&ColumnDef> {
        self.column_index(name)
            .and_then(|idx| self.columns.get(idx))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DataRow {
    pub id: u64,
    pub cells: Vec<CellValue>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SortDirection {
    Asc,
    Desc,
}

impl SortDirection {
    pub fn toggle(self) -> Self {
        match self {
            Self::Asc => Self::Desc,
            Self::Desc => Self::Asc,
        }
    }

    pub fn toggle_cycle(current: Option<Self>) -> Option<Self> {
        match current {
            None => Some(Self::Asc),
            Some(Self::Asc) => Some(Self::Desc),
            Some(Self::Desc) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SortSpec {
    pub column: String,
    pub direction: SortDirection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CompareOp {
    Eq,
    Ne,
    Gt,
    Gte,
    Lt,
    Lte,
    Like,
    Contains,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LogicalOp {
    And,
    Or,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilterLiteral {
    Text(String),
    Number { raw: String, has_currency: bool },
    Boolean(bool),
    Null,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Predicate {
    Comparison {
        column: String,
        op: CompareOp,
        value: FilterLiteral,
    },
    Binary {
        left: Box<Predicate>,
        op: LogicalOp,
        right: Box<Predicate>,
    },
    Not(Box<Predicate>),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueryPlan {
    pub dataset: Option<String>,
    pub select_columns: Option<Vec<String>>,
    pub filter: Option<Predicate>,
    pub sort: Option<SortSpec>,
    pub limit: Option<usize>,
    pub free_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QueryResult {
    pub dataset: String,
    pub columns: Vec<ColumnDef>,
    pub rows: Vec<DataRow>,
    pub total_matching: usize,
    pub total_rows: usize,
}

impl QueryResult {
    pub fn empty() -> Self {
        Self {
            dataset: String::new(),
            columns: Vec::new(),
            rows: Vec::new(),
            total_matching: 0,
            total_rows: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatasetSummary {
    pub dataset: String,
    pub row_count: usize,
    pub column_count: usize,
    pub positive_amount_sum_cents: i64,
    pub negative_amount_sum_cents: i64,
    pub net_amount_cents: i64,
}

impl DatasetSummary {
    pub fn empty() -> Self {
        Self {
            dataset: String::new(),
            row_count: 0,
            column_count: 0,
            positive_amount_sum_cents: 0,
            negative_amount_sum_cents: 0,
            net_amount_cents: 0,
        }
    }
}

pub trait DataSource: Send + Sync {
    fn list_datasets(&self) -> Vec<DatasetMeta>;
    fn schema(&self, dataset: &str) -> Result<DatasetSchema, IdbxError>;
    fn query(&self, dataset: &str, plan: &QueryPlan) -> Result<QueryResult, IdbxError>;
    fn summary(&self, dataset: &str) -> Result<DatasetSummary, IdbxError>;
    fn create_table(
        &mut self,
        name: &str,
        description: &str,
        columns: &[ColumnDef],
    ) -> Result<(), IdbxError>;
    fn add_column(&mut self, dataset: &str, column: &ColumnDef) -> Result<(), IdbxError>;
    fn insert_row(&mut self, dataset: &str, cells: &[CellValue]) -> Result<u64, IdbxError>;
    fn update_cell(
        &mut self,
        dataset: &str,
        row_id: u64,
        column: &str,
        value: CellValue,
    ) -> Result<(), IdbxError>;
    fn delete_rows(&mut self, dataset: &str, row_ids: &[u64]) -> Result<usize, IdbxError>;
    fn replace_or_import_table(
        &mut self,
        meta: DatasetMeta,
        schema: DatasetSchema,
        rows: Vec<Vec<CellValue>>,
    ) -> Result<(), IdbxError>;
}

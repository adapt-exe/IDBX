use crate::data::model::{
    CompareOp, FilterLiteral, LogicalOp, Predicate, QueryPlan, SortDirection, SortSpec,
};
use crate::error::IdbxError;

pub struct QueryParser;

impl QueryParser {
    pub fn parse(input: &str) -> Result<QueryPlan, IdbxError> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Ok(QueryPlan::default());
        }
        if !starts_with_sql_keyword(trimmed) {
            return Ok(QueryPlan {
                free_text: Some(trimmed.to_owned()),
                ..QueryPlan::default()
            });
        }
        let tokens = tokenize(input)?;
        let mut parser = Parser::new(&tokens, input.len());
        parser.parse_sql()
    }
}

fn starts_with_sql_keyword(trimmed: &str) -> bool {
    let word: String = trimmed
        .chars()
        .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
        .collect();
    matches!(
        word.to_ascii_uppercase().as_str(),
        "SELECT" | "WHERE" | "ORDER" | "LIMIT" | "FROM"
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TokenKind {
    Ident(String),
    StringLit(String),
    Number { raw: String, has_currency: bool },
    Star,
    Comma,
    LParen,
    RParen,
    Eq,
    Ne,
    Gt,
    Gte,
    Lt,
    Lte,
    Semicolon,
}

#[derive(Debug, Clone)]
struct Token {
    kind: TokenKind,
    pos: usize,
}

fn tokenize(input: &str) -> Result<Vec<Token>, IdbxError> {
    let mut tokens = Vec::new();
    let bytes = input.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }

        let pos = i;
        if let Some((kind, next_i)) = lex_punct_or_op(bytes, i)? {
            tokens.push(Token { kind, pos });
            i = next_i;
            continue;
        }

        match b {
            b'\'' | b'"' => {
                let (lit, next_i) = lex_string(input, i)?;
                tokens.push(Token {
                    kind: TokenKind::StringLit(lit),
                    pos,
                });
                i = next_i;
            }
            b'+' | b'-' | b'$' | b'0'..=b'9' => {
                let (raw, has_currency, next_i) = lex_number(input, i)?;
                tokens.push(Token {
                    kind: TokenKind::Number { raw, has_currency },
                    pos,
                });
                i = next_i;
            }
            b'.' if i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit() => {
                let (raw, has_currency, next_i) = lex_number(input, i)?;
                tokens.push(Token {
                    kind: TokenKind::Number { raw, has_currency },
                    pos,
                });
                i = next_i;
            }
            b'A'..=b'Z' | b'a'..=b'z' | b'_' => {
                let mut end = i + 1;
                while end < bytes.len() && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_')
                {
                    end += 1;
                }
                tokens.push(Token {
                    kind: TokenKind::Ident(input[i..end].to_owned()),
                    pos,
                });
                i = end;
            }
            _ => {
                return Err(IdbxError::QueryParse {
                    position: pos,
                    message: format!(
                        "unexpected character '{}'",
                        input[pos..].chars().next().unwrap_or('?')
                    ),
                });
            }
        }
    }

    Ok(tokens)
}

fn lex_punct_or_op(bytes: &[u8], i: usize) -> Result<Option<(TokenKind, usize)>, IdbxError> {
    let next_byte = bytes.get(i + 1).copied();
    let res = match bytes[i] {
        b'*' => Some((TokenKind::Star, i + 1)),
        b',' => Some((TokenKind::Comma, i + 1)),
        b'(' => Some((TokenKind::LParen, i + 1)),
        b')' => Some((TokenKind::RParen, i + 1)),
        b';' => Some((TokenKind::Semicolon, i + 1)),
        b'=' => Some((TokenKind::Eq, i + 1)),
        b'!' => {
            if next_byte == Some(b'=') {
                Some((TokenKind::Ne, i + 2))
            } else {
                return Err(IdbxError::QueryParse {
                    position: i,
                    message: "unexpected '!' (expected '!=')".to_owned(),
                });
            }
        }
        b'>' => {
            if next_byte == Some(b'=') {
                Some((TokenKind::Gte, i + 2))
            } else {
                Some((TokenKind::Gt, i + 1))
            }
        }
        b'<' => match next_byte {
            Some(b'=') => Some((TokenKind::Lte, i + 2)),
            Some(b'>') => Some((TokenKind::Ne, i + 2)),
            _ => Some((TokenKind::Lt, i + 1)),
        },
        _ => None,
    };
    Ok(res)
}

fn lex_string(input: &str, start: usize) -> Result<(String, usize), IdbxError> {
    let bytes = input.as_bytes();
    let quote = bytes[start] as char;
    let mut out = String::new();
    let mut idx = start + 1;
    let rest = &input[idx..];
    let mut chars = rest.char_indices();

    while let Some((offset, ch)) = chars.next() {
        if ch == '\\' {
            let Some((_, escaped)) = chars.next() else {
                return Err(IdbxError::QueryParse {
                    position: start,
                    message: "unterminated escape sequence in string literal".to_owned(),
                });
            };
            match escaped {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                '\\' | '\'' | '"' => out.push(escaped),
                other => {
                    out.push('\\');
                    out.push(other);
                }
            }
            continue;
        }
        if ch == quote {
            let next_pos = idx + offset + ch.len_utf8();
            if input[next_pos..].starts_with(quote) {
                chars.next();
                out.push(quote);
                continue;
            }
            idx = next_pos;
            return Ok((out, idx));
        }
        out.push(ch);
    }

    Err(IdbxError::QueryParse {
        position: start,
        message: "unterminated string literal".to_owned(),
    })
}

fn lex_number(input: &str, start: usize) -> Result<(String, bool, usize), IdbxError> {
    let bytes = input.as_bytes();
    let mut i = start;
    let mut raw = String::new();
    let mut saw_sign = false;

    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        raw.push(bytes[i] as char);
        saw_sign = true;
        i += 1;
    }

    let mut has_currency = false;
    if i < bytes.len() && bytes[i] == b'$' {
        has_currency = true;
        i += 1;
        if !saw_sign && i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            raw.push(bytes[i] as char);
            i += 1;
        }
    }

    let mut has_digits = false;
    let mut group_digits = 0usize;
    let mut seen_comma = false;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_digit() {
            raw.push(b as char);
            has_digits = true;
            group_digits += 1;
            i += 1;
        } else if b == b',' && is_valid_thousands_group(bytes, i, group_digits, seen_comma) {
            seen_comma = true;
            group_digits = 0;
            i += 1;
        } else {
            break;
        }
    }

    if i < bytes.len() && bytes[i] == b'.' {
        if i + 1 >= bytes.len() || !bytes[i + 1].is_ascii_digit() {
            return Err(IdbxError::QueryParse {
                position: i,
                message: "invalid decimal number literal".to_owned(),
            });
        }
        raw.push('.');
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            raw.push(bytes[i] as char);
            has_digits = true;
            i += 1;
        }
    }

    if !has_digits {
        return Err(IdbxError::QueryParse {
            position: start,
            message: "expected numeric literal".to_owned(),
        });
    }

    if i < bytes.len() && (bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' || bytes[i] == b'.') {
        return Err(IdbxError::QueryParse {
            position: i,
            message: "invalid trailing characters in numeric literal".to_owned(),
        });
    }

    Ok((raw, has_currency, i))
}

fn is_valid_thousands_group(
    bytes: &[u8],
    comma_idx: usize,
    preceding_digits: usize,
    seen_comma: bool,
) -> bool {
    let prefix_ok = if seen_comma {
        preceding_digits == 3
    } else {
        (1..=3).contains(&preceding_digits)
    };
    if !prefix_ok || comma_idx + 3 >= bytes.len() {
        return false;
    }
    let three_digits = bytes[comma_idx + 1].is_ascii_digit()
        && bytes[comma_idx + 2].is_ascii_digit()
        && bytes[comma_idx + 3].is_ascii_digit();
    let fourth_not_digit = !bytes
        .get(comma_idx + 4)
        .is_some_and(u8::is_ascii_digit);
    three_digits && fourth_not_digit
}

fn is_reserved_keyword(ident: &str) -> bool {
    matches!(
        ident.to_ascii_uppercase().as_str(),
        "SELECT"
            | "FROM"
            | "WHERE"
            | "ORDER"
            | "BY"
            | "LIMIT"
            | "AND"
            | "OR"
            | "NOT"
            | "LIKE"
            | "CONTAINS"
            | "ASC"
            | "DESC"
            | "IS"
            | "NULL"
            | "TRUE"
            | "FALSE"
    )
}

struct Parser<'a> {
    tokens: &'a [Token],
    idx: usize,
    input_len: usize,
}

impl<'a> Parser<'a> {
    fn new(tokens: &'a [Token], input_len: usize) -> Self {
        Self {
            tokens,
            idx: 0,
            input_len,
        }
    }

    fn peek(&self) -> Option<&'a Token> {
        self.tokens.get(self.idx)
    }

    fn current_pos(&self) -> usize {
        self.peek().map_or(self.input_len, |tok| tok.pos)
    }

    fn peek_keyword(&self, kw: &str) -> bool {
        matches!(
            self.peek().map(|t| &t.kind),
            Some(TokenKind::Ident(ident)) if ident.eq_ignore_ascii_case(kw)
        )
    }

    fn consume_keyword(&mut self, kw: &str) -> bool {
        if self.peek_keyword(kw) {
            self.idx += 1;
            true
        } else {
            false
        }
    }

    fn expect_ident(&mut self, what: &str) -> Result<String, IdbxError> {
        let pos = self.current_pos();
        match self.peek().map(|t| &t.kind) {
            Some(TokenKind::Ident(name)) if !is_reserved_keyword(name) => {
                let cloned = name.clone();
                self.idx += 1;
                Ok(cloned)
            }
            Some(TokenKind::Ident(name)) => Err(IdbxError::QueryParse {
                position: pos,
                message: format!("unexpected keyword '{name}' where {what} was expected"),
            }),
            Some(_) => Err(IdbxError::QueryParse {
                position: pos,
                message: format!("expected {what}"),
            }),
            None => Err(IdbxError::QueryParse {
                position: pos,
                message: format!("unexpected end of query: expected {what}"),
            }),
        }
    }

    fn parse_sql(&mut self) -> Result<QueryPlan, IdbxError> {
        let mut plan = QueryPlan::default();

        if self.consume_keyword("SELECT") {
            plan.select_columns = self.parse_select_list()?;
        }

        if self.consume_keyword("FROM") {
            plan.dataset = Some(self.expect_ident("dataset name")?);
        }

        if self.consume_keyword("WHERE") {
            plan.filter = Some(self.parse_or()?);
        }

        if self.consume_keyword("ORDER") {
            let pos = self.current_pos();
            if !self.consume_keyword("BY") {
                return Err(IdbxError::QueryParse {
                    position: pos,
                    message: "expected 'BY' after 'ORDER'".to_owned(),
                });
            }
            let column = self.expect_ident("sort column name")?;
            let direction = if self.consume_keyword("ASC") {
                SortDirection::Asc
            } else if self.consume_keyword("DESC") {
                SortDirection::Desc
            } else {
                SortDirection::Asc
            };
            plan.sort = Some(SortSpec { column, direction });
        }

        if self.consume_keyword("LIMIT") {
            plan.limit = Some(self.parse_limit()?);
        }

        if matches!(self.peek().map(|t| &t.kind), Some(TokenKind::Semicolon)) {
            self.idx += 1;
        }

        if let Some(extra) = self.peek() {
            return Err(IdbxError::QueryParse {
                position: extra.pos,
                message: format!("unexpected token {:?}", extra.kind),
            });
        }

        Ok(plan)
    }

    fn parse_select_list(&mut self) -> Result<Option<Vec<String>>, IdbxError> {
        if matches!(self.peek().map(|t| &t.kind), Some(TokenKind::Star)) {
            self.idx += 1;
            return Ok(None);
        }

        let mut cols = Vec::new();
        cols.push(self.expect_ident("column name or '*'")?);
        while matches!(self.peek().map(|t| &t.kind), Some(TokenKind::Comma)) {
            self.idx += 1;
            cols.push(self.expect_ident("column name after ','")?);
        }
        Ok(Some(cols))
    }

    fn parse_limit(&mut self) -> Result<usize, IdbxError> {
        let pos = self.current_pos();
        match self.peek().map(|t| &t.kind) {
            Some(TokenKind::Number {
                raw,
                has_currency: false,
            }) => {
                if raw.starts_with('-') || raw.contains('.') {
                    return Err(IdbxError::QueryParse {
                        position: pos,
                        message: "LIMIT must be a non-negative integer".to_owned(),
                    });
                }
                let cleaned = raw.trim_start_matches('+');
                let limit = cleaned.parse::<usize>().map_err(|_| IdbxError::QueryParse {
                    position: pos,
                    message: format!("invalid LIMIT value '{raw}'"),
                })?;
                self.idx += 1;
                Ok(limit)
            }
            _ => Err(IdbxError::QueryParse {
                position: pos,
                message: "expected non-negative integer after LIMIT".to_owned(),
            }),
        }
    }

    fn parse_or(&mut self) -> Result<Predicate, IdbxError> {
        let mut left = self.parse_and()?;
        while self.consume_keyword("OR") {
            let right = self.parse_and()?;
            left = Predicate::Binary {
                left: Box::new(left),
                op: LogicalOp::Or,
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Predicate, IdbxError> {
        let mut left = self.parse_unary()?;
        while self.consume_keyword("AND") {
            let right = self.parse_unary()?;
            left = Predicate::Binary {
                left: Box::new(left),
                op: LogicalOp::And,
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Predicate, IdbxError> {
        if self.consume_keyword("NOT") {
            let inner = self.parse_unary()?;
            return Ok(Predicate::Not(Box::new(inner)));
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<Predicate, IdbxError> {
        if matches!(self.peek().map(|t| &t.kind), Some(TokenKind::LParen)) {
            self.idx += 1;
            let expr = self.parse_or()?;
            let pos = self.current_pos();
            if matches!(self.peek().map(|t| &t.kind), Some(TokenKind::RParen)) {
                self.idx += 1;
                return Ok(expr);
            }
            return Err(IdbxError::QueryParse {
                position: pos,
                message: "expected closing ')'".to_owned(),
            });
        }
        self.parse_comparison()
    }

    fn parse_comparison(&mut self) -> Result<Predicate, IdbxError> {
        let column = self.expect_ident("column name")?;

        if self.consume_keyword("IS") {
            let negated = self.consume_keyword("NOT");
            let null_pos = self.current_pos();
            if !self.consume_keyword("NULL") {
                return Err(IdbxError::QueryParse {
                    position: null_pos,
                    message: "expected 'NULL' after 'IS'".to_owned(),
                });
            }
            let op = if negated {
                CompareOp::Ne
            } else {
                CompareOp::Eq
            };
            return Ok(Predicate::Comparison {
                column,
                op,
                value: FilterLiteral::Null,
            });
        }

        let negated = self.consume_keyword("NOT");
        let op = self.parse_compare_op(negated)?;
        let value = self.parse_literal()?;

        let predicate = Predicate::Comparison { column, op, value };
        if negated {
            Ok(Predicate::Not(Box::new(predicate)))
        } else {
            Ok(predicate)
        }
    }

    fn parse_compare_op(&mut self, after_not: bool) -> Result<CompareOp, IdbxError> {
        let pos = self.current_pos();
        let Some(tok) = self.peek() else {
            return Err(IdbxError::QueryParse {
                position: pos,
                message: "expected comparison operator".to_owned(),
            });
        };

        if after_not {
            if self.consume_keyword("LIKE") {
                return Ok(CompareOp::Like);
            }
            if self.consume_keyword("CONTAINS") {
                return Ok(CompareOp::Contains);
            }
            return Err(IdbxError::QueryParse {
                position: pos,
                message: "expected 'LIKE' or 'CONTAINS' after 'NOT'".to_owned(),
            });
        }

        let op = match &tok.kind {
            TokenKind::Eq => CompareOp::Eq,
            TokenKind::Ne => CompareOp::Ne,
            TokenKind::Gt => CompareOp::Gt,
            TokenKind::Gte => CompareOp::Gte,
            TokenKind::Lt => CompareOp::Lt,
            TokenKind::Lte => CompareOp::Lte,
            TokenKind::Ident(kw) if kw.eq_ignore_ascii_case("LIKE") => CompareOp::Like,
            TokenKind::Ident(kw) if kw.eq_ignore_ascii_case("CONTAINS") => CompareOp::Contains,
            _ => {
                return Err(IdbxError::QueryParse {
                    position: pos,
                    message: "expected comparison operator (=, !=, <>, >, >=, <, <=, LIKE, CONTAINS)"
                        .to_owned(),
                });
            }
        };
        self.idx += 1;
        Ok(op)
    }

    fn parse_literal(&mut self) -> Result<FilterLiteral, IdbxError> {
        let pos = self.current_pos();
        let Some(tok) = self.peek() else {
            return Err(IdbxError::QueryParse {
                position: pos,
                message: "expected literal value".to_owned(),
            });
        };

        let lit = match &tok.kind {
            TokenKind::StringLit(s) => FilterLiteral::Text(s.clone()),
            TokenKind::Number { raw, has_currency } => FilterLiteral::Number {
                raw: raw.clone(),
                has_currency: *has_currency,
            },
            TokenKind::Ident(word) if word.eq_ignore_ascii_case("TRUE") => {
                FilterLiteral::Boolean(true)
            }
            TokenKind::Ident(word) if word.eq_ignore_ascii_case("FALSE") => {
                FilterLiteral::Boolean(false)
            }
            TokenKind::Ident(word) if word.eq_ignore_ascii_case("NULL") => FilterLiteral::Null,
            _ => {
                return Err(IdbxError::QueryParse {
                    position: pos,
                    message: "expected literal value (quoted string, number, boolean, or NULL)"
                        .to_owned(),
                });
            }
        };
        self.idx += 1;
        Ok(lit)
    }
}

//! Custom entities: validated definitions, DDL generation and safe parameterized CRUD SQL builders.
//! The SQL is the same on SQLite and PostgreSQL (see `cms_core::db`): columns are TEXT, BIGINT or
//! DOUBLE PRECISION, ids and timestamps are generated here and bound. All identifiers are validated
//! against a strict pattern and quoted; all values are checked against the field type and bound, so
//! nothing user-provided is ever interpolated.
use chrono::{NaiveDate, NaiveDateTime};
use cms_core::db::{self, Kind};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FieldType {
    Uuid,
    String,
    Text,
    #[serde(alias = "integer")]
    Int,
    #[serde(alias = "bigint")]
    BigInt,
    #[serde(alias = "number", alias = "numeric")]
    Decimal,
    Float,
    #[serde(alias = "bool")]
    Boolean,
    Json,
    #[serde(alias = "timestamp")]
    DateTime,
    Date,
}

impl FieldType {
    /// Column type. Booleans are stored as 0/1; ids, JSON, dates and timestamps as text.
    pub fn sql(&self) -> &'static str {
        match self {
            FieldType::Int | FieldType::BigInt | FieldType::Boolean => "BIGINT",
            FieldType::Decimal | FieldType::Float => "DOUBLE PRECISION",
            _ => "TEXT",
        }
    }
}

/// A bound parameter, in one of the types the `Any` driver carries.
#[derive(Debug, Clone, PartialEq)]
pub enum Bind {
    Text(String),
    Int(i64),
    Float(f64),
}

/// SQL text and its parameters, in placeholder order.
pub type Query = (String, Vec<Bind>);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldDef {
    #[serde(rename = "type")]
    pub ty: FieldType,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub primary: bool,
    #[serde(default)]
    pub unique: bool,
    #[serde(default)]
    pub default: Option<Value>,
    #[serde(default)]
    pub max_length: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EntityDef {
    pub name: String,
    pub table: String,
    /// Ordered: primary key first, then alphabetical.
    pub fields: Vec<(String, FieldDef)>,
}

#[derive(Deserialize)]
struct RawEntity {
    name: String,
    fields: std::collections::BTreeMap<String, FieldDef>,
}

pub fn valid_ident(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 40
        && s.chars().next().map(|c| c.is_ascii_lowercase()).unwrap_or(false)
        && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn q(ident: &str) -> String {
    format!("\"{}\"", ident.replace('"', "\"\""))
}

impl EntityDef {
    /// Parse and validate a definition coming from Lua (as JSON).
    pub fn from_value(plugin_id: &str, v: Value) -> Result<EntityDef, String> {
        let raw: RawEntity = serde_json::from_value(v).map_err(|e| format!("invalid entity definition: {e}"))?;
        if !valid_ident(&raw.name) {
            return Err(format!("invalid entity name '{}'", raw.name));
        }
        if raw.fields.is_empty() {
            return Err("entity needs at least one field".into());
        }
        let mut fields: Vec<(String, FieldDef)> = Vec::new();
        for (n, f) in raw.fields {
            if !valid_ident(&n) {
                return Err(format!("invalid field name '{n}'"));
            }
            fields.push((n, f));
        }
        let primaries: Vec<_> = fields.iter().filter(|(_, f)| f.primary).collect();
        if primaries.len() > 1 {
            return Err("only one primary field is supported".into());
        }
        if let Some((_, p)) = primaries.first() {
            if !matches!(p.ty, FieldType::Uuid | FieldType::Int | FieldType::BigInt | FieldType::String) {
                return Err("primary field must be uuid, int, bigint or string".into());
            }
        } else {
            if fields.iter().any(|(n, _)| n == "id") {
                return Err("field 'id' must be declared primary (or renamed)".into());
            }
            fields.push((
                "id".into(),
                FieldDef { ty: FieldType::Uuid, required: true, primary: true, unique: false, default: None, max_length: None },
            ));
        }
        for auto in ["created_at", "updated_at"] {
            if !fields.iter().any(|(n, _)| n == auto) {
                fields.push((
                    auto.into(),
                    FieldDef { ty: FieldType::DateTime, required: false, primary: false, unique: false, default: None, max_length: None },
                ));
            }
        }
        fields.sort_by(|a, b| (!a.1.primary, &a.0).cmp(&(!b.1.primary, &b.0)));
        Ok(EntityDef { table: format!("plugin_{}_{}", plugin_id, raw.name), name: raw.name, fields })
    }

    pub fn field(&self, name: &str) -> Option<&FieldDef> {
        self.fields.iter().find(|(n, _)| n == name).map(|(_, f)| f)
    }

    fn pk(&self) -> (&str, &FieldDef) {
        let (n, f) = self.fields.iter().find(|(_, f)| f.primary).expect("pk exists");
        (n, f)
    }

    /// A row as JSON: json fields are parsed and boolean fields become true/false.
    pub fn row_to_json(&self, row: &db::Row) -> Value {
        let of = |ty: FieldType| -> Vec<&str> { self.fields.iter().filter(|(_, f)| f.ty == ty).map(|(n, _)| n.as_str()).collect() };
        db::row_to_json(row, &of(FieldType::Json), &of(FieldType::Boolean))
    }

    /// `kind` only matters for auto-increment integer primary keys, which each database spells differently.
    pub fn create_table_sql(&self, kind: Kind) -> String {
        let mut cols = Vec::new();
        for (n, f) in &self.fields {
            let mut c = format!("{} ", q(n));
            if f.primary && f.default.is_none() && matches!(f.ty, FieldType::Int | FieldType::BigInt) {
                c.push_str(match kind {
                    Kind::Sqlite => "INTEGER PRIMARY KEY AUTOINCREMENT",
                    Kind::Postgres => "BIGINT GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY",
                });
            } else {
                c.push_str(f.ty.sql());
                if f.primary {
                    c.push_str(" NOT NULL PRIMARY KEY");
                } else {
                    if f.required {
                        c.push_str(" NOT NULL");
                    }
                    if f.unique {
                        c.push_str(" UNIQUE");
                    }
                }
            }
            if let Some(lit) = f.default.as_ref().and_then(|d| default_literal(n, f, d)) {
                c.push_str(&format!(" DEFAULT {lit}"));
            }
            cols.push(c);
        }
        format!("CREATE TABLE IF NOT EXISTS {} ({})", q(&self.table), cols.join(", "))
    }

    /// Value generated here when an insert leaves the field out: uuid primary keys and timestamps.
    fn generated(&self, name: &str, f: &FieldDef, now: &str) -> Option<Bind> {
        match (f.ty, &f.default) {
            (FieldType::Uuid, None) if f.primary => Some(Bind::Text(db::new_id())),
            (FieldType::DateTime, None) if name == "created_at" || name == "updated_at" => Some(Bind::Text(now.to_string())),
            (FieldType::DateTime, Some(Value::String(s))) if s == "now" => Some(Bind::Text(now.to_string())),
            _ => None,
        }
    }

    pub fn insert_sql(&self, data: &Map<String, Value>) -> Result<Query, String> {
        let mut cols = Vec::new();
        let mut phs = Vec::new();
        let mut binds = Vec::new();
        for (k, _) in data.iter() {
            if self.field(k).is_none() {
                return Err(format!("unknown field '{k}'"));
            }
        }
        let now = db::now();
        for (n, f) in &self.fields {
            let value = match data.get(n) {
                Some(v) if !v.is_null() => Some(coerce(n, f, v)?),
                _ => self.generated(n, f, &now),
            };
            match value {
                Some(b) => {
                    binds.push(b);
                    cols.push(q(n));
                    phs.push(format!("${}", binds.len()));
                }
                None => {
                    // integer primary keys are assigned by the database
                    let auto_pk = f.primary && matches!(f.ty, FieldType::Int | FieldType::BigInt);
                    if (f.required || f.primary) && !auto_pk && f.default.is_none() {
                        return Err(format!("field '{n}' is required"));
                    }
                }
            }
        }
        let t = q(&self.table);
        let sql = if cols.is_empty() {
            format!("INSERT INTO {t} DEFAULT VALUES RETURNING *")
        } else {
            format!("INSERT INTO {t} ({}) VALUES ({}) RETURNING *", cols.join(", "), phs.join(", "))
        };
        Ok((sql, binds))
    }

    fn where_clause(&self, filter: Option<&Value>, binds: &mut Vec<Bind>) -> Result<String, String> {
        let Some(Value::Object(map)) = filter else {
            return match filter {
                None | Some(Value::Null) => Ok(String::new()),
                _ => Err("where must be an object".into()),
            };
        };
        let mut conds = Vec::new();
        let mut keys: Vec<_> = map.keys().collect();
        keys.sort();
        for k in keys {
            let v = &map[k];
            let f = self.field(k).ok_or_else(|| format!("unknown field '{k}' in where"))?;
            let col = q(k);
            let bind = |val: &Value, binds: &mut Vec<Bind>| -> Result<usize, String> {
                binds.push(coerce(k, f, val)?);
                Ok(binds.len())
            };
            let push = |op: &str, val: &Value, binds: &mut Vec<Bind>| -> Result<String, String> { Ok(format!("{col} {op} ${}", bind(val, binds)?)) };
            let text_only = |op: &str| -> Result<(), String> {
                if matches!(f.ty, FieldType::String | FieldType::Text) { Ok(()) } else { Err(format!("{op} only valid on string fields")) }
            };
            match v {
                Value::Null => conds.push(format!("{col} IS NULL")),
                Value::Object(ops) if f.ty != FieldType::Json => {
                    let mut ok: Vec<_> = ops.keys().collect();
                    ok.sort();
                    for op in ok {
                        let val = &ops[op];
                        let c = match op.as_str() {
                            "eq" if val.is_null() => format!("{col} IS NULL"),
                            "ne" if val.is_null() => format!("{col} IS NOT NULL"),
                            "eq" => push("=", val, binds)?,
                            "ne" => push("<>", val, binds)?,
                            "gt" => push(">", val, binds)?,
                            "gte" => push(">=", val, binds)?,
                            "lt" => push("<", val, binds)?,
                            "lte" => push("<=", val, binds)?,
                            // Backslash escapes % and _ on both databases.
                            "like" => {
                                text_only("like")?;
                                format!("{col} LIKE ${} ESCAPE '\\'", bind(val, binds)?)
                            }
                            "ilike" => {
                                text_only("ilike")?;
                                format!("lower({col}) LIKE lower(${}) ESCAPE '\\'", bind(val, binds)?)
                            }
                            "is_null" => {
                                if val.as_bool().unwrap_or(true) { format!("{col} IS NULL") } else { format!("{col} IS NOT NULL") }
                            }
                            "in" => {
                                let arr = val.as_array().ok_or("'in' needs a list")?;
                                if arr.is_empty() {
                                    "1 = 0".to_string()
                                } else if arr.len() > 500 {
                                    return Err("'in' list too long".into());
                                } else {
                                    let mut ph = Vec::new();
                                    for a in arr {
                                        ph.push(format!("${}", bind(a, binds)?));
                                    }
                                    format!("{col} IN ({})", ph.join(", "))
                                }
                            }
                            other => return Err(format!("unknown operator '{other}'")),
                        };
                        conds.push(c);
                    }
                }
                other => conds.push(push("=", other, binds)?),
            }
        }
        if conds.is_empty() { Ok(String::new()) } else { Ok(format!(" WHERE {}", conds.join(" AND "))) }
    }

    fn order_clause(&self, order: Option<&Value>) -> Result<String, String> {
        let items: Vec<String> = match order {
            None | Some(Value::Null) => return Ok(String::new()),
            Some(Value::String(s)) => vec![s.clone()],
            Some(Value::Array(a)) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
            _ => return Err("order_by must be a string or list of strings".into()),
        };
        let mut out = Vec::new();
        for it in items {
            let mut parts = it.split_whitespace();
            let col = parts.next().ok_or("empty order_by")?;
            if self.field(col).is_none() {
                return Err(format!("unknown field '{col}' in order_by"));
            }
            let dir = match parts.next().map(|d| d.to_ascii_lowercase()) {
                None => "ASC",
                Some(d) if d == "asc" => "ASC",
                Some(d) if d == "desc" => "DESC",
                Some(d) => return Err(format!("bad order direction '{d}'")),
            };
            out.push(format!("{} {dir}", q(col)));
        }
        if out.is_empty() { Ok(String::new()) } else { Ok(format!(" ORDER BY {}", out.join(", "))) }
    }

    /// opts: { where, order_by, limit, offset }
    pub fn select_sql(&self, opts: &Value, one: bool) -> Result<Query, String> {
        let mut binds = Vec::new();
        let t = q(&self.table);
        let wh = self.where_clause(opts.get("where"), &mut binds)?;
        let ord = self.order_clause(opts.get("order_by"))?;
        let limit = if one { 1 } else { opts.get("limit").and_then(|l| l.as_i64()).unwrap_or(100).clamp(1, 1000) };
        let offset = opts.get("offset").and_then(|l| l.as_i64()).unwrap_or(0).max(0);
        Ok((format!("SELECT * FROM {t}{wh}{ord} LIMIT {limit} OFFSET {offset}"), binds))
    }

    /// One row with one column, `count`.
    pub fn count_sql(&self, opts: &Value) -> Result<Query, String> {
        let mut binds = Vec::new();
        let t = q(&self.table);
        let wh = self.where_clause(opts.get("where"), &mut binds)?;
        Ok((format!("SELECT count(*) AS \"count\" FROM {t}{wh}"), binds))
    }

    /// `pk = $n` for a row id; a nil id matches nothing.
    fn pk_cond(&self, id: &Value, binds: &mut Vec<Bind>) -> Result<String, String> {
        if id.is_null() {
            return Ok("1 = 0".into());
        }
        let (pk, pkf) = self.pk();
        binds.push(coerce(pk, pkf, id)?);
        Ok(format!("{} = ${}", q(pk), binds.len()))
    }

    pub fn update_sql(&self, id: &Value, data: &Map<String, Value>) -> Result<Query, String> {
        let mut sets = Vec::new();
        let mut binds = Vec::new();
        let mut keys: Vec<_> = data.keys().collect();
        keys.sort();
        for k in keys {
            let f = self.field(k).ok_or_else(|| format!("unknown field '{k}'"))?;
            if f.primary {
                return Err("cannot update primary key".into());
            }
            if k == "created_at" {
                continue;
            }
            let v = &data[k];
            if v.is_null() && f.required {
                return Err(format!("field '{k}' is required"));
            }
            if v.is_null() {
                sets.push(format!("{} = NULL", q(k)));
            } else {
                binds.push(coerce(k, f, v)?);
                sets.push(format!("{} = ${}", q(k), binds.len()));
            }
        }
        if self.field("updated_at").is_some_and(|f| f.ty == FieldType::DateTime) && !data.contains_key("updated_at") {
            binds.push(Bind::Text(db::now()));
            sets.push(format!("\"updated_at\" = ${}", binds.len()));
        }
        if sets.is_empty() {
            return Err("nothing to update".into());
        }
        let cond = self.pk_cond(id, &mut binds)?;
        Ok((format!("UPDATE {} SET {} WHERE {cond} RETURNING *", q(&self.table), sets.join(", ")), binds))
    }

    pub fn delete_sql(&self, id: &Value) -> Result<Query, String> {
        let mut binds = Vec::new();
        let cond = self.pk_cond(id, &mut binds)?;
        Ok((format!("DELETE FROM {} WHERE {cond} RETURNING *", q(&self.table)), binds))
    }

    pub fn find_by_id_sql(&self, id: &Value) -> Result<Query, String> {
        let mut binds = Vec::new();
        let cond = self.pk_cond(id, &mut binds)?;
        Ok((format!("SELECT * FROM {} WHERE {cond}", q(&self.table)), binds))
    }
}

/// A declared default as a SQL literal. `default = "now"` on a datetime is applied at insert instead.
fn default_literal(name: &str, f: &FieldDef, d: &Value) -> Option<String> {
    if f.ty == FieldType::DateTime && d.as_str() == Some("now") {
        return None;
    }
    match coerce(name, &FieldDef { max_length: None, ..f.clone() }, d).ok()? {
        Bind::Text(s) => Some(format!("'{}'", s.replace('\'', "''"))),
        Bind::Int(i) => Some(i.to_string()),
        Bind::Float(x) => Some(format!("{x:?}")),
    }
}

/// A timestamp from a plugin in stored form: RFC 3339, or `YYYY-MM-DD[ HH:MM:SS]` taken as UTC, or `now`.
fn datetime(s: &str) -> Option<String> {
    if s == "now" {
        return Some(db::now());
    }
    if let Some(t) = db::parse_ts(s) {
        return Some(db::ts(t));
    }
    let naive = ["%Y-%m-%d %H:%M:%S%.f", "%Y-%m-%dT%H:%M:%S%.f"]
        .iter()
        .find_map(|fmt| NaiveDateTime::parse_from_str(s, fmt).ok())
        .or_else(|| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok().and_then(|d| d.and_hms_opt(0, 0, 0)))?;
    Some(db::ts(naive.and_utc()))
}

/// Validate a value against its field type and convert it to the stored representation.
fn coerce(name: &str, f: &FieldDef, v: &Value) -> Result<Bind, String> {
    let bad = |what: &str| format!("field '{name}' expects {what}");
    Ok(match (f.ty, v) {
        (FieldType::String | FieldType::Text, Value::String(s)) => {
            if let Some(m) = f.max_length {
                if s.chars().count() > m {
                    return Err(format!("field '{name}' exceeds max length {m}"));
                }
            }
            Bind::Text(s.clone())
        }
        (FieldType::String | FieldType::Text, Value::Number(n)) => Bind::Text(n.to_string()),
        (FieldType::Uuid, Value::String(s)) => Bind::Text(uuid::Uuid::parse_str(s).map_err(|_| bad("a uuid"))?.to_string()),
        (FieldType::Int | FieldType::BigInt, Value::Number(n)) => {
            if let Some(i) = n.as_i64() {
                Bind::Int(i)
            } else if let Some(fl) = n.as_f64().filter(|x| x.fract() == 0.0 && x.abs() < 9e15) {
                Bind::Int(fl as i64)
            } else {
                return Err(bad("an integer"));
            }
        }
        (FieldType::Int | FieldType::BigInt, Value::String(s)) => Bind::Int(s.trim().parse::<i64>().map_err(|_| bad("an integer"))?),
        (FieldType::Decimal | FieldType::Float, Value::Number(n)) => Bind::Float(n.as_f64().ok_or_else(|| bad("a number"))?),
        (FieldType::Decimal | FieldType::Float, Value::String(s)) => {
            Bind::Float(s.trim().parse::<f64>().ok().filter(|x| x.is_finite()).ok_or_else(|| bad("a number"))?)
        }
        (FieldType::Boolean, Value::Bool(b)) => Bind::Int(db::flag(*b)),
        (FieldType::Json, v) => Bind::Text(db::json(v)),
        (FieldType::DateTime, Value::String(s)) => Bind::Text(datetime(s.trim()).ok_or_else(|| bad("an RFC 3339 datetime"))?),
        (FieldType::Date, Value::String(s)) => {
            let d = NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").map_err(|_| bad("a date (YYYY-MM-DD)"))?;
            Bind::Text(d.format("%Y-%m-%d").to_string())
        }
        (FieldType::String | FieldType::Text, _) => return Err(bad("a string")),
        (FieldType::Uuid, _) => return Err(bad("a uuid")),
        (FieldType::Int | FieldType::BigInt, _) => return Err(bad("an integer")),
        (FieldType::Decimal | FieldType::Float, _) => return Err(bad("a number")),
        (FieldType::Boolean, _) => return Err(bad("a boolean")),
        (FieldType::DateTime | FieldType::Date, _) => return Err(bad("a date string")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ent() -> EntityDef {
        EntityDef::from_value(
            "shop",
            json!({"name":"product","fields":{
                "id":{"type":"uuid","primary":true},
                "title":{"type":"string","required":true},
                "price":{"type":"decimal","required":true},
                "meta":{"type":"json"},
                "stock":{"type":"integer","default":3},
                "due":{"type":"datetime"},
                "active":{"type":"boolean","default":true}}}),
        )
        .unwrap()
    }

    #[test]
    fn ddl_namespaced_and_portable() {
        let e = ent();
        assert_eq!(e.table, "plugin_shop_product");
        for kind in [Kind::Sqlite, Kind::Postgres] {
            let sql = e.create_table_sql(kind);
            assert!(sql.starts_with("CREATE TABLE IF NOT EXISTS \"plugin_shop_product\" ("));
            assert!(sql.contains("\"id\" TEXT NOT NULL PRIMARY KEY"));
            assert!(sql.contains("\"title\" TEXT NOT NULL"));
            assert!(sql.contains("\"price\" DOUBLE PRECISION NOT NULL"));
            assert!(sql.contains("\"active\" BIGINT DEFAULT 1"));
            assert!(sql.contains("\"stock\" BIGINT DEFAULT 3"));
            assert!(sql.contains("\"meta\" TEXT"));
            assert!(sql.contains("\"created_at\" TEXT"));
            let low = sql.to_lowercase();
            for pg_only in ["now()", "gen_random_uuid", "::", "jsonb", "timestamptz", "boolean", "uuid"] {
                assert!(!low.contains(pg_only), "{pg_only} in {sql}");
            }
        }
    }

    #[test]
    fn auto_increment_primary_key_per_database() {
        let e = EntityDef::from_value("p", json!({"name":"n","fields":{"id":{"type":"integer","primary":true},"t":{"type":"string","default":"it's"}}})).unwrap();
        assert!(e.create_table_sql(Kind::Sqlite).contains("\"id\" INTEGER PRIMARY KEY AUTOINCREMENT"));
        assert!(e.create_table_sql(Kind::Postgres).contains("\"id\" BIGINT GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY"));
        assert!(e.create_table_sql(Kind::Sqlite).contains("\"t\" TEXT DEFAULT 'it''s'"));
        // the database assigns the id
        let (sql, binds) = e.insert_sql(json!({"t":"x"}).as_object().unwrap()).unwrap();
        assert!(sql.contains("(\"created_at\", \"t\", \"updated_at\") VALUES ($1, $2, $3) RETURNING *"), "{sql}");
        assert_eq!(binds.len(), 3);
    }

    #[test]
    fn insert_is_parameterized() {
        let e = ent();
        let (sql, binds) = e.insert_sql(json!({"title":"x'; DROP TABLE y;--","price":12}).as_object().unwrap()).unwrap();
        assert!(!sql.contains("DROP"));
        // id, created_at, price, title, updated_at: the id and timestamps are generated here
        assert_eq!(binds.len(), 5);
        assert!(matches!(&binds[0], Bind::Text(id) if uuid::Uuid::parse_str(id).is_ok()));
        assert!(matches!(&binds[1], Bind::Text(t) if db::parse_ts(t).is_some()));
        assert_eq!(binds[2], Bind::Float(12.0));
        assert!(e.insert_sql(json!({"title":"x"}).as_object().unwrap()).is_err());
        assert!(e.insert_sql(json!({"title":"x","price":1,"nope":1}).as_object().unwrap()).is_err());
    }

    #[test]
    fn values_are_converted_to_stored_types() {
        let e = ent();
        let data = json!({"title":"x","price":"1.5","active":false,"stock":"7","meta":{"a":[1,true]},"due":"2026-01-02T05:04:05+02:00"});
        let (sql, binds) = e.insert_sql(data.as_object().unwrap()).unwrap();
        assert!(sql.contains("(\"id\", \"active\", \"created_at\", \"due\", \"meta\", \"price\", \"stock\", \"title\", \"updated_at\")"), "{sql}");
        assert_eq!(binds[1], Bind::Int(0));
        assert_eq!(binds[3], Bind::Text("2026-01-02T03:04:05.000Z".into()));
        assert_eq!(binds[4], Bind::Text("{\"a\":[1,true]}".into()));
        assert_eq!(binds[5], Bind::Float(1.5));
        assert_eq!(binds[6], Bind::Int(7));
        for bad in [json!({"active":1}), json!({"stock":1.5}), json!({"price":"abc"}), json!({"due":"tomorrow"}), json!({"title":true})] {
            let mut d = json!({"title":"x","price":1});
            d.as_object_mut().unwrap().extend(bad.as_object().unwrap().clone());
            assert!(e.insert_sql(d.as_object().unwrap()).is_err(), "{bad}");
        }
        assert_eq!(datetime("2026-01-02 03:04:05").unwrap(), "2026-01-02T03:04:05.000Z");
        assert_eq!(datetime("2026-01-02").unwrap(), "2026-01-02T00:00:00.000Z");
    }

    #[test]
    fn select_where_and_injection() {
        let e = ent();
        let (sql, binds) = e
            .select_sql(&json!({"where":{"active":true,"price":{"gt":10}},"order_by":"price desc","limit":5}), false)
            .unwrap();
        assert_eq!(sql, "SELECT * FROM \"plugin_shop_product\" WHERE \"active\" = $1 AND \"price\" > $2 ORDER BY \"price\" DESC LIMIT 5 OFFSET 0");
        assert_eq!(binds, vec![Bind::Int(1), Bind::Float(10.0)]);
        assert!(e.select_sql(&json!({"where":{"title; drop":1}}), false).is_err());
        assert!(e.select_sql(&json!({"order_by":"price; drop table x"}), false).is_err());
    }

    #[test]
    fn where_operators() {
        let e = ent();
        let wh = |w: Value| e.count_sql(&json!({ "where": w })).unwrap();
        assert_eq!(wh(json!({})).0, "SELECT count(*) AS \"count\" FROM \"plugin_shop_product\"");
        let (sql, binds) = wh(json!({"title":{"ilike":"%Tea%"}}));
        assert!(sql.ends_with("WHERE lower(\"title\") LIKE lower($1) ESCAPE '\\'"), "{sql}");
        assert_eq!(binds, vec![Bind::Text("%Tea%".into())]);
        assert!(wh(json!({"title":{"like":"T%"}})).0.ends_with("WHERE \"title\" LIKE $1 ESCAPE '\\'"));
        assert!(wh(json!({"due":{"is_null":true}})).0.ends_with("WHERE \"due\" IS NULL"));
        assert!(wh(json!({"due":{"is_null":false}})).0.ends_with("WHERE \"due\" IS NOT NULL"));
        assert!(wh(json!({"due":null})).0.ends_with("WHERE \"due\" IS NULL"));
        assert!(wh(json!({"stock":{"ne":null}})).0.ends_with("WHERE \"stock\" IS NOT NULL"));
        let (sql, binds) = wh(json!({"stock":{"in":[1,"2"],"lte":9}}));
        assert!(sql.ends_with("WHERE \"stock\" IN ($1, $2) AND \"stock\" <= $3"), "{sql}");
        assert_eq!(binds, vec![Bind::Int(1), Bind::Int(2), Bind::Int(9)]);
        assert!(wh(json!({"stock":{"in":[]}})).0.ends_with("WHERE 1 = 0"));
        assert!(e.count_sql(&json!({"where":{"stock":{"like":"1%"}}})).is_err());
        assert!(e.count_sql(&json!({"where":{"stock":{"gt":null}}})).is_err());
        assert!(e.count_sql(&json!({"where":{"stock":{"between":1}}})).is_err());
    }

    #[test]
    fn bad_entities() {
        assert!(EntityDef::from_value("p", json!({"name":"Bad Name","fields":{"a":{"type":"string"}}})).is_err());
        assert!(EntityDef::from_value("p", json!({"name":"x","fields":{}})).is_err());
        assert!(EntityDef::from_value("p", json!({"name":"x","fields":{"a":{"type":"weird"}}})).is_err());
    }

    #[test]
    fn update_delete() {
        let e = ent();
        let id = json!("11111111-1111-1111-1111-111111111111");
        let (sql, b) = e.update_sql(&id, json!({"price":5}).as_object().unwrap()).unwrap();
        assert_eq!(sql, "UPDATE \"plugin_shop_product\" SET \"price\" = $1, \"updated_at\" = $2 WHERE \"id\" = $3 RETURNING *");
        assert_eq!(b.len(), 3);
        assert!(e.delete_sql(&json!("nope")).is_err());
        assert_eq!(e.delete_sql(&id).unwrap().0, "DELETE FROM \"plugin_shop_product\" WHERE \"id\" = $1 RETURNING *");
        // a nil id matches nothing
        assert_eq!(e.find_by_id_sql(&Value::Null).unwrap().0, "SELECT * FROM \"plugin_shop_product\" WHERE 1 = 0");
    }
}

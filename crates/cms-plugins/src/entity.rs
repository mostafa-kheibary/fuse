//! Custom entities: validated definitions, DDL generation and safe parameterized CRUD SQL builders.
//! All identifiers are validated against a strict pattern and quoted; all values are bound as text
//! parameters with an explicit cast (`($n::text)::<type>`), so nothing user-provided is ever interpolated.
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
    pub fn pg(&self) -> &'static str {
        match self {
            FieldType::Uuid => "uuid",
            FieldType::String | FieldType::Text => "text",
            FieldType::Int => "integer",
            FieldType::BigInt => "bigint",
            FieldType::Decimal => "numeric",
            FieldType::Float => "double precision",
            FieldType::Boolean => "boolean",
            FieldType::Json => "jsonb",
            FieldType::DateTime => "timestamptz",
            FieldType::Date => "date",
        }
    }
}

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

    pub fn create_table_sql(&self) -> String {
        let mut cols = Vec::new();
        for (n, f) in &self.fields {
            let mut c = format!("{} ", q(n));
            let auto = n == "created_at" || n == "updated_at";
            if f.primary && f.default.is_none() && matches!(f.ty, FieldType::Int | FieldType::BigInt) {
                c.push_str(if f.ty == FieldType::Int { "serial" } else { "bigserial" });
            } else {
                c.push_str(f.ty.pg());
            }
            if f.primary {
                c.push_str(" PRIMARY KEY");
                if f.ty == FieldType::Uuid && f.default.is_none() {
                    c.push_str(" DEFAULT gen_random_uuid()");
                }
            } else {
                if f.required {
                    c.push_str(" NOT NULL");
                }
                if f.unique {
                    c.push_str(" UNIQUE");
                }
            }
            if let Some(d) = &f.default {
                if let Some(lit) = default_literal(f.ty, d) {
                    c.push_str(&format!(" DEFAULT {lit}"));
                }
            } else if auto {
                c.push_str(" DEFAULT now()");
            }
            cols.push(c);
        }
        format!("CREATE TABLE IF NOT EXISTS {} ({})", q(&self.table), cols.join(", "))
    }

    /// Validate + coerce a value for a field, returning its text bind representation.
    fn bind_value(&self, field: &str, v: &Value) -> Result<Option<String>, String> {
        let f = self.field(field).ok_or_else(|| format!("unknown field '{field}'"))?;
        coerce(field, f, v)
    }

    pub fn insert_sql(&self, data: &Map<String, Value>) -> Result<(String, Vec<Option<String>>), String> {
        let mut cols = Vec::new();
        let mut phs = Vec::new();
        let mut binds = Vec::new();
        for (k, _) in data.iter() {
            if self.field(k).is_none() {
                return Err(format!("unknown field '{k}'"));
            }
        }
        for (n, f) in &self.fields {
            match data.get(n) {
                Some(v) if !v.is_null() => {
                    binds.push(self.bind_value(n, v)?);
                    cols.push(q(n));
                    phs.push(format!("(${}::text)::{}", binds.len(), f.ty.pg()));
                }
                _ => {
                    if f.required && !f.primary && f.default.is_none() {
                        return Err(format!("field '{n}' is required"));
                    }
                }
            }
        }
        let t = q(&self.table);
        let sql = if cols.is_empty() {
            format!("INSERT INTO {t} DEFAULT VALUES RETURNING to_jsonb({t}.*)")
        } else {
            format!("INSERT INTO {t} ({}) VALUES ({}) RETURNING to_jsonb({t}.*)", cols.join(", "), phs.join(", "))
        };
        Ok((sql, binds))
    }

    fn where_clause(&self, filter: Option<&Value>, binds: &mut Vec<Option<String>>) -> Result<String, String> {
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
            let ty = f.ty.pg();
            let push = |op: &str, val: &Value, binds: &mut Vec<Option<String>>| -> Result<String, String> {
                binds.push(coerce(k, f, val)?);
                Ok(format!("{col} {op} (${}::text)::{ty}", binds.len()))
            };
            match v {
                Value::Null => conds.push(format!("{col} IS NULL")),
                Value::Object(ops) if f.ty != FieldType::Json => {
                    let mut ok: Vec<_> = ops.keys().collect();
                    ok.sort();
                    for op in ok {
                        let val = &ops[op];
                        let c = match op.as_str() {
                            "eq" => push("=", val, binds)?,
                            "ne" => push("<>", val, binds)?,
                            "gt" => push(">", val, binds)?,
                            "gte" => push(">=", val, binds)?,
                            "lt" => push("<", val, binds)?,
                            "lte" => push("<=", val, binds)?,
                            "like" => {
                                if !matches!(f.ty, FieldType::String | FieldType::Text) {
                                    return Err("like only valid on string fields".into());
                                }
                                push("LIKE", val, binds)?
                            }
                            "ilike" => {
                                if !matches!(f.ty, FieldType::String | FieldType::Text) {
                                    return Err("ilike only valid on string fields".into());
                                }
                                push("ILIKE", val, binds)?
                            }
                            "is_null" => {
                                if val.as_bool().unwrap_or(true) { format!("{col} IS NULL") } else { format!("{col} IS NOT NULL") }
                            }
                            "in" => {
                                let arr = val.as_array().ok_or("'in' needs a list")?;
                                if arr.is_empty() {
                                    "FALSE".to_string()
                                } else if arr.len() > 500 {
                                    return Err("'in' list too long".into());
                                } else {
                                    let mut ph = Vec::new();
                                    for a in arr {
                                        binds.push(coerce(k, f, a)?);
                                        ph.push(format!("(${}::text)::{ty}", binds.len()));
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
    pub fn select_sql(&self, opts: &Value, one: bool) -> Result<(String, Vec<Option<String>>), String> {
        let mut binds = Vec::new();
        let t = q(&self.table);
        let wh = self.where_clause(opts.get("where"), &mut binds)?;
        let ord = self.order_clause(opts.get("order_by"))?;
        let limit = if one { 1 } else { opts.get("limit").and_then(|l| l.as_i64()).unwrap_or(100).clamp(1, 1000) };
        let offset = opts.get("offset").and_then(|l| l.as_i64()).unwrap_or(0).max(0);
        Ok((format!("SELECT to_jsonb({t}.*) FROM {t}{wh}{ord} LIMIT {limit} OFFSET {offset}"), binds))
    }

    pub fn count_sql(&self, opts: &Value) -> Result<(String, Vec<Option<String>>), String> {
        let mut binds = Vec::new();
        let t = q(&self.table);
        let wh = self.where_clause(opts.get("where"), &mut binds)?;
        Ok((format!("SELECT jsonb_build_object('count', count(*)) FROM {t}{wh}"), binds))
    }

    pub fn update_sql(&self, id: &Value, data: &Map<String, Value>) -> Result<(String, Vec<Option<String>>), String> {
        let (pk, pkf) = self.pk();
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
                binds.push(self.bind_value(k, v)?);
                sets.push(format!("{} = (${}::text)::{}", q(k), binds.len(), f.ty.pg()));
            }
        }
        if self.field("updated_at").is_some() && !data.contains_key("updated_at") {
            sets.push("\"updated_at\" = now()".into());
        }
        if sets.is_empty() {
            return Err("nothing to update".into());
        }
        binds.push(coerce(pk, pkf, id)?);
        let t = q(&self.table);
        Ok((
            format!("UPDATE {t} SET {} WHERE {} = (${}::text)::{} RETURNING to_jsonb({t}.*)", sets.join(", "), q(pk), binds.len(), pkf.ty.pg()),
            binds,
        ))
    }

    pub fn delete_sql(&self, id: &Value) -> Result<(String, Vec<Option<String>>), String> {
        let (pk, pkf) = self.pk();
        let t = q(&self.table);
        Ok((
            format!("DELETE FROM {t} WHERE {} = ($1::text)::{} RETURNING to_jsonb({t}.*)", q(pk), pkf.ty.pg()),
            vec![coerce(pk, pkf, id)?],
        ))
    }

    pub fn find_by_id_sql(&self, id: &Value) -> Result<(String, Vec<Option<String>>), String> {
        let (pk, pkf) = self.pk();
        let t = q(&self.table);
        Ok((
            format!("SELECT to_jsonb({t}.*) FROM {t} WHERE {} = ($1::text)::{}", q(pk), pkf.ty.pg()),
            vec![coerce(pk, pkf, id)?],
        ))
    }
}

fn default_literal(ty: FieldType, d: &Value) -> Option<String> {
    let esc = |s: &str| format!("'{}'", s.replace('\'', "''"));
    match (ty, d) {
        (FieldType::Boolean, Value::Bool(b)) => Some(b.to_string()),
        (FieldType::Int | FieldType::BigInt, Value::Number(n)) if n.is_i64() => Some(n.to_string()),
        (FieldType::Decimal | FieldType::Float, Value::Number(n)) => Some(n.to_string()),
        (FieldType::String | FieldType::Text, Value::String(s)) => Some(esc(s)),
        (FieldType::Json, v) => Some(format!("{}::jsonb", esc(&v.to_string()))),
        (FieldType::Uuid | FieldType::Date, Value::String(s)) => Some(format!("{}::{}", esc(s), ty.pg())),
        (FieldType::DateTime, Value::String(s)) if s == "now" => Some("now()".into()),
        (FieldType::DateTime, Value::String(s)) => Some(format!("{}::timestamptz", esc(s))),
        _ => None,
    }
}

fn coerce(name: &str, f: &FieldDef, v: &Value) -> Result<Option<String>, String> {
    let bad = |what: &str| format!("field '{name}' expects {what}");
    Ok(match (f.ty, v) {
        (_, Value::Null) => None,
        (FieldType::String | FieldType::Text, Value::String(s)) => {
            if let Some(m) = f.max_length {
                if s.chars().count() > m {
                    return Err(format!("field '{name}' exceeds max length {m}"));
                }
            }
            Some(s.clone())
        }
        (FieldType::String | FieldType::Text, Value::Number(n)) => Some(n.to_string()),
        (FieldType::Uuid, Value::String(s)) => {
            uuid::Uuid::parse_str(s).map_err(|_| bad("a uuid"))?;
            Some(s.clone())
        }
        (FieldType::Int | FieldType::BigInt, Value::Number(n)) => {
            if let Some(i) = n.as_i64() {
                Some(i.to_string())
            } else if let Some(fl) = n.as_f64().filter(|x| x.fract() == 0.0 && x.abs() < 9e15) {
                Some((fl as i64).to_string())
            } else {
                return Err(bad("an integer"));
            }
        }
        (FieldType::Int | FieldType::BigInt, Value::String(s)) => {
            s.parse::<i64>().map_err(|_| bad("an integer"))?;
            Some(s.clone())
        }
        (FieldType::Decimal | FieldType::Float, Value::Number(n)) => Some(n.to_string()),
        (FieldType::Decimal | FieldType::Float, Value::String(s)) => {
            s.parse::<f64>().map_err(|_| bad("a number"))?;
            Some(s.clone())
        }
        (FieldType::Boolean, Value::Bool(b)) => Some(b.to_string()),
        (FieldType::Json, v) => Some(v.to_string()),
        (FieldType::DateTime | FieldType::Date, Value::String(s)) => Some(s.clone()),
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
                "active":{"type":"boolean","default":true}}}),
        )
        .unwrap()
    }

    #[test]
    fn ddl_namespaced() {
        let e = ent();
        assert_eq!(e.table, "plugin_shop_product");
        let sql = e.create_table_sql();
        assert!(sql.contains("\"plugin_shop_product\""));
        assert!(sql.contains("\"id\" uuid PRIMARY KEY DEFAULT gen_random_uuid()"));
        assert!(sql.contains("\"active\" boolean DEFAULT true"));
    }

    #[test]
    fn insert_is_parameterized() {
        let e = ent();
        let (sql, binds) = e.insert_sql(json!({"title":"x'; DROP TABLE y;--","price":12}).as_object().unwrap()).unwrap();
        assert!(!sql.contains("DROP"));
        assert_eq!(binds.len(), 2);
        assert!(e.insert_sql(json!({"title":"x"}).as_object().unwrap()).is_err());
        assert!(e.insert_sql(json!({"title":"x","price":1,"nope":1}).as_object().unwrap()).is_err());
    }

    #[test]
    fn select_where_and_injection() {
        let e = ent();
        let (sql, binds) = e
            .select_sql(&json!({"where":{"active":true,"price":{"gt":10}},"order_by":"price desc","limit":5}), false)
            .unwrap();
        assert!(sql.contains("WHERE"));
        assert!(sql.contains("ORDER BY \"price\" DESC"));
        assert!(sql.contains("LIMIT 5"));
        assert_eq!(binds.len(), 2);
        assert!(e.select_sql(&json!({"where":{"title; drop":1}}), false).is_err());
        assert!(e.select_sql(&json!({"order_by":"price; drop table x"}), false).is_err());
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
        assert!(sql.contains("updated_at"));
        assert_eq!(b.len(), 2);
        assert!(e.delete_sql(&json!("nope")).is_err());
        assert!(e.delete_sql(&id).is_ok());
    }
}

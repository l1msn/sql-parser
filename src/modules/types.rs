use serde::{Deserialize, Serialize};

// Columns can be "*" (string) or array of SelectColumn
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Columns {
    Star(String), // "*"
    List(Vec<SelectColumn>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelectColumn {
    pub expr: Expr,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#as: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(bound = "")]
pub struct AST {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub with: Option<Vec<With>>,
    pub r#type: String, // "select", "insert", "update", "delete"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distinct: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub columns: Option<Columns>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<Vec<Table>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#where: Option<Where>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub groupby: Option<Vec<OrderBy>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub having: Option<Having>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub orderby: Option<Vec<OrderBy>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<Limit>,
    // For INSERT
    #[serde(skip_serializing_if = "Option::is_none")]
    pub table: Option<Vec<Table>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub values: Option<Vec<Vec<Value>>>,
    // For UPDATE
    #[serde(skip_serializing_if = "Option::is_none")]
    pub set: Option<Vec<Set>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct With {
    pub name: String,
    pub stmt: Box<AST>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub columns: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Table {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub db: Option<String>,
    pub table: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#as: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Column {
    #[serde(rename = "type")]
    pub expr_type: String, // "column_ref", "aggr_func", etc.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub table: Option<String>,
    pub column: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<Column>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Where {
    #[serde(rename = "type")]
    pub expr_type: String, // "binary_expr", "unary_expr", etc.
    pub operator: String,
    pub left: Box<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub right: Option<Box<Expr>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Expr {
    Column(Column),
    Value(Value),
    Binary(Box<Where>),
    Function(Function),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    String(String),
    Number(f64),
    Boolean(bool),
    Null,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderBy {
    pub expr: Column,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#type: Option<String>, // "ASC", "DESC"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Having {
    #[serde(rename = "type")]
    pub expr_type: String,
    pub operator: String,
    pub left: Box<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub right: Option<Box<Expr>>,
}

// For function calls and aggregates
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Function {
    #[serde(rename = "type")]
    pub expr_type: String, // "function"
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub args: Option<FunctionArgs>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FunctionArgs {
    Expr(Vec<Expr>),
    Asterisk(String), // "*"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Limit {
    pub value: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Set {
    pub column: String,
    pub value: Value,
}

use sqlparser::dialect::GenericDialect;
use sqlparser::parser::Parser as SqlParser;
use crate::modules::types::*;

pub struct Parser {
    dialect: GenericDialect,
}

impl Parser {
    pub fn new() -> Self {
        Self {
            dialect: GenericDialect {},
        }
    }

    pub fn astify(&self, query: &str) -> Result<AST, String> {
        let ast = SqlParser::parse_sql(&self.dialect, query)
            .map_err(|e| format!("Parse error: {}", e))?;
        
        if ast.is_empty() {
            return Err("Empty SQL statement".to_string());
        }

        match &ast[0] {
            sqlparser::ast::Statement::Query(query) => self.parse_select(query),
            sqlparser::ast::Statement::Insert { .. } => self.parse_insert(&ast[0]),
            sqlparser::ast::Statement::Update { .. } => self.parse_update(&ast[0]),
            sqlparser::ast::Statement::Delete { .. } => self.parse_delete(&ast[0]),
            _ => Err(format!("Unsupported statement type")),
        }
    }

    fn parse_select(&self, query: &sqlparser::ast::Query) -> Result<AST, String> {
        let body = match query.body.as_ref() {
            sqlparser::ast::SetExpr::Select(select) => select,
            _ => return Err("Only SELECT queries are supported".to_string()),
        };

        let mut ast = AST {
            with: None,
            r#type: "select".to_string(),
            options: None,
            distinct: Some(body.distinct.is_some()),
            columns: None,
            from: None,
            r#where: None,
            groupby: None,
            having: None,
            orderby: None,
            limit: None,
            table: None,
            values: None,
            set: None,
        };

        // Parse WITH clause
        if let Some(with) = &query.with {
            ast.with = Some(
                with.cte_tables
                    .iter()
                    .map(|cte| With {
                        name: cte.alias.name.value.clone(),
                        stmt: Box::new(self.parse_select(&cte.query).unwrap_or_default()),
                        columns: None,
                    })
                    .collect(),
            );
        }

        // Parse columns
        if body.projection.is_empty() {
            ast.columns = Some(Columns::Star("*".to_string()));
        } else {
            let select_columns: Vec<SelectColumn> = body
                .projection
                .iter()
                .filter_map(|item| self.parse_select_item(item))
                .collect();
            
            if select_columns.len() == 1 {
                if let Expr::Column(ref col) = select_columns[0].expr {
                    if col.column == "*" && col.table.is_none() {
                        ast.columns = Some(Columns::Star("*".to_string()));
                    } else {
                        ast.columns = Some(Columns::List(select_columns));
                    }
                } else {
                    ast.columns = Some(Columns::List(select_columns));
                }
            } else if !select_columns.is_empty() {
                ast.columns = Some(Columns::List(select_columns));
            }
        }

        // Parse FROM clause
        if !body.from.is_empty() {
            let tables: Result<Vec<Table>, String> = body.from
                .iter()
                .map(|table_with_joins| self.parse_table(&table_with_joins.relation))
                .collect();
            ast.from = Some(tables?);
        }

        // Parse WHERE clause
        if let Some(selection) = &body.selection {
            if let Some(where_expr) = self.parse_expr(selection) {
                ast.r#where = Some(where_expr);
            }
        }

        // Parse GROUP BY
        if let sqlparser::ast::GroupByExpr::All = body.group_by {
            // Handle ALL
        } else if let sqlparser::ast::GroupByExpr::Expressions(exprs) = &body.group_by {
            if !exprs.is_empty() {
                ast.groupby = Some(
                    exprs
                        .iter()
                        .filter_map(|expr| self.parse_order_by_expr(expr))
                        .collect(),
                );
            }
        }

        // Parse HAVING
        if let Some(having) = &body.having {
            if let Some(where_expr) = self.parse_expr(having) {
                ast.having = Some(Having {
                    expr_type: where_expr.expr_type,
                    operator: where_expr.operator,
                    left: where_expr.left,
                    right: where_expr.right,
                });
            }
        }

        // Parse ORDER BY
        if !query.order_by.is_empty() {
            ast.orderby = Some(
                query.order_by
                    .iter()
                    .filter_map(|order| self.parse_order_by(order))
                    .collect(),
            );
        }

        // Parse LIMIT
        if let Some(limit) = &query.limit {
            ast.limit = Some(self.parse_limit(limit));
        }

        Ok(ast)
    }

    fn parse_select_item(&self, item: &sqlparser::ast::SelectItem) -> Option<SelectColumn> {
        match item {
            sqlparser::ast::SelectItem::UnnamedExpr(expr) => {
                let parsed_expr = self.expr_to_enum(expr);
                Some(SelectColumn {
                    expr: parsed_expr,
                    r#as: None,
                })
            }
            sqlparser::ast::SelectItem::ExprWithAlias { expr, alias } => {
                let parsed_expr = self.expr_to_enum(expr);
                Some(SelectColumn {
                    expr: parsed_expr,
                    r#as: Some(alias.value.clone()),
                })
            }
            sqlparser::ast::SelectItem::Wildcard(_) => Some(SelectColumn {
                expr: Expr::Column(Column {
                    expr_type: "column_ref".to_string(),
                    table: None,
                    column: "*".to_string(),
                    args: None,
                }),
                r#as: None,
            }),
            _ => None,
        }
    }

    fn parse_table(&self, relation: &sqlparser::ast::TableFactor) -> Result<Table, String> {
        self.parse_table_factor(relation)
    }

    fn parse_table_factor(&self, relation: &sqlparser::ast::TableFactor) -> Result<Table, String> {
        match relation {
            sqlparser::ast::TableFactor::Table { name, alias, .. } => {
                let table_name = name.0.last().map(|i| i.value.clone()).unwrap_or_default();
                Ok(Table {
                    db: if name.0.len() > 1 {
                        Some(name.0[0].value.clone())
                    } else {
                        None
                    },
                    table: table_name,
                    r#as: alias.as_ref().map(|a| a.name.value.clone()),
                })
            }
            _ => Err("Unsupported table factor".to_string()),
        }
    }

    fn parse_from_table(&self, from: &sqlparser::ast::FromTable) -> Result<Table, String> {
        // FromTable is just TableFactor wrapped, try to match it directly
        match from {
            sqlparser::ast::TableFactor::Table { name, alias, .. } => {
                let table_name = name.0.last().map(|i| i.value.clone()).unwrap_or_default();
                Ok(Table {
                    db: if name.0.len() > 1 {
                        Some(name.0[0].value.clone())
                    } else {
                        None
                    },
                    table: table_name,
                    r#as: alias.as_ref().map(|a| a.name.value.clone()),
                })
            }
            _ => Err("Unsupported FromTable type".to_string()),
        }
    }

    fn parse_expr(&self, expr: &sqlparser::ast::Expr) -> Option<Where> {
        match expr {
            sqlparser::ast::Expr::BinaryOp { left, op, right } => {
                Some(Where {
                    expr_type: "binary_expr".to_string(),
                    operator: self.op_to_string(op),
                    left: Box::new(self.expr_to_enum(left)),
                    right: Some(Box::new(self.expr_to_enum(right))),
                })
            }
            _ => None,
        }
    }

    fn op_to_string(&self, op: &sqlparser::ast::BinaryOperator) -> String {
        match op {
            sqlparser::ast::BinaryOperator::Plus => "+",
            sqlparser::ast::BinaryOperator::Minus => "-",
            sqlparser::ast::BinaryOperator::Multiply => "*",
            sqlparser::ast::BinaryOperator::Divide => "/",
            sqlparser::ast::BinaryOperator::Modulo => "%",
            sqlparser::ast::BinaryOperator::StringConcat => "||",
            sqlparser::ast::BinaryOperator::Gt => ">",
            sqlparser::ast::BinaryOperator::Lt => "<",
            sqlparser::ast::BinaryOperator::GtEq => ">=",
            sqlparser::ast::BinaryOperator::LtEq => "<=",
            sqlparser::ast::BinaryOperator::Eq => "=",
            sqlparser::ast::BinaryOperator::NotEq => "!=",
            sqlparser::ast::BinaryOperator::And => "AND",
            sqlparser::ast::BinaryOperator::Or => "OR",
            sqlparser::ast::BinaryOperator::BitwiseOr => "|",
            sqlparser::ast::BinaryOperator::BitwiseAnd => "&",
            sqlparser::ast::BinaryOperator::BitwiseXor => "^",
            sqlparser::ast::BinaryOperator::PGBitwiseXor => "#",
            sqlparser::ast::BinaryOperator::PGBitwiseShiftLeft => "<<",
            sqlparser::ast::BinaryOperator::PGBitwiseShiftRight => ">>",
            sqlparser::ast::BinaryOperator::Spaceship => "<=>",
            _ => "?",
        }.to_string()
    }

    fn expr_to_enum(&self, expr: &sqlparser::ast::Expr) -> Expr {
        match expr {
            sqlparser::ast::Expr::Identifier(ident) => Expr::Column(Column {
                expr_type: "column_ref".to_string(),
                table: None,
                column: ident.value.clone(),
                args: None,
            }),
            sqlparser::ast::Expr::CompoundIdentifier(idents) => {
                if idents.len() == 2 {
                    Expr::Column(Column {
                        expr_type: "column_ref".to_string(),
                        table: Some(idents[0].value.clone()),
                        column: idents[1].value.clone(),
                        args: None,
                    })
                } else if idents.len() == 1 {
                    Expr::Column(Column {
                        expr_type: "column_ref".to_string(),
                        table: None,
                        column: idents[0].value.clone(),
                        args: None,
                    })
                } else {
                    Expr::Column(Column {
                        expr_type: "column_ref".to_string(),
                        table: None,
                        column: idents.last().map(|i| i.value.clone()).unwrap_or_default(),
                        args: None,
                    })
                }
            }
            sqlparser::ast::Expr::Value(val) => Expr::Value(self.parse_value(val)),
            sqlparser::ast::Expr::Function(func) => {
                let args: Vec<Expr> = func.args.iter()
                    .filter_map(|arg| {
                        match arg {
                            sqlparser::ast::FunctionArg::Unnamed(expr) => {
                                match expr {
                                    sqlparser::ast::FunctionArgExpr::Expr(e) => Some(self.expr_to_enum(e)),
                                    sqlparser::ast::FunctionArgExpr::QualifiedWildcard(_) => None,
                                    sqlparser::ast::FunctionArgExpr::Wildcard => None,
                                }
                            }
                            sqlparser::ast::FunctionArg::Named { arg, .. } => {
                                match arg {
                                    sqlparser::ast::FunctionArgExpr::Expr(e) => Some(self.expr_to_enum(e)),
                                    sqlparser::ast::FunctionArgExpr::QualifiedWildcard(_) => None,
                                    sqlparser::ast::FunctionArgExpr::Wildcard => None,
                                }
                            }
                        }
                    })
                    .collect();
                Expr::Function(Function {
                    expr_type: "function".to_string(),
                    name: func.name.to_string(),
                    args: Some(FunctionArgs::Expr(args)),
                })
            }
            sqlparser::ast::Expr::BinaryOp { left, op, right } => {
                Expr::Binary(Box::new(Where {
                    expr_type: "binary_expr".to_string(),
                    operator: self.op_to_string(op),
                    left: Box::new(self.expr_to_enum(left)),
                    right: Some(Box::new(self.expr_to_enum(right))),
                }))
            }
            _ => Expr::Value(Value::String("".to_string())),
        }
    }

    fn parse_value(&self, val: &sqlparser::ast::Value) -> Value {
        match val {
            sqlparser::ast::Value::SingleQuotedString(s) => Value::String(s.clone()),
            sqlparser::ast::Value::DoubleQuotedString(s) => Value::String(s.clone()),
            sqlparser::ast::Value::Number(n, _) => {
                Value::Number(n.parse().unwrap_or(0.0))
            }
            sqlparser::ast::Value::Boolean(b) => Value::Boolean(*b),
            sqlparser::ast::Value::Null => Value::Null,
            _ => Value::String("".to_string()),
        }
    }

    fn parse_order_by_expr(&self, expr: &sqlparser::ast::Expr) -> Option<OrderBy> {
        if let sqlparser::ast::Expr::Identifier(ident) = expr {
            Some(OrderBy {
                expr: Column {
                    expr_type: "column_ref".to_string(),
                    table: None,
                    column: ident.value.clone(),
                    args: None,
                },
                r#type: None,
            })
        } else {
            None
        }
    }

    fn parse_order_by(&self, order: &sqlparser::ast::OrderByExpr) -> Option<OrderBy> {
        if let sqlparser::ast::Expr::Identifier(ident) = &order.expr {
            Some(OrderBy {
                expr: Column {
                    expr_type: "column_ref".to_string(),
                    table: None,
                    column: ident.value.clone(),
                    args: None,
                },
                r#type: match &order.asc {
                    Some(true) => Some("ASC".to_string()),
                    Some(false) => Some("DESC".to_string()),
                    None => None,
                },
            })
        } else {
            None
        }
    }

    fn parse_limit(&self, limit: &sqlparser::ast::Expr) -> Limit {
        // TODO: Properly parse limit expression
        Limit {
            value: Value::Number(0.0),
            offset: None,
        }
    }

    fn parse_insert(&self, stmt: &sqlparser::ast::Statement) -> Result<AST, String> {
        if let sqlparser::ast::Statement::Insert {
            table_name,
            columns: _,
            source,
            ..
        } = stmt
        {
            let mut ast = AST {
                with: None,
                r#type: "insert".to_string(),
                options: None,
                distinct: None,
                columns: None,
                from: None,
                r#where: None,
                groupby: None,
                having: None,
                orderby: None,
                limit: None,
                table: Some(vec![Table {
                    db: if table_name.0.len() > 1 {
                        Some(table_name.0[0].value.clone())
                    } else {
                        None
                    },
                    table: table_name.0.last().map(|i| i.value.clone()).unwrap_or_default(),
                    r#as: None,
                }]),
                values: None,
                set: None,
            };

            if let Some(query) = source {
                if let sqlparser::ast::SetExpr::Values(values) = query.body.as_ref() {
                    ast.values = Some(
                        values.rows
                            .iter()
                            .map(|row| {
                                row.iter()
                                    .map(|expr| self.parse_value_from_expr(expr))
                                    .collect()
                            })
                            .collect(),
                    );
                }
            }

            Ok(ast)
        } else {
            Err("Not an INSERT statement".to_string())
        }
    }

    fn parse_value_from_expr(&self, expr: &sqlparser::ast::Expr) -> Value {
        match expr {
            sqlparser::ast::Expr::Value(val) => self.parse_value(val),
            _ => Value::String("".to_string()),
        }
    }

    fn parse_update(&self, stmt: &sqlparser::ast::Statement) -> Result<AST, String> {
        if let sqlparser::ast::Statement::Update {
            table,
            assignments,
            from: _,
            selection,
            ..
        } = stmt
        {
            let mut ast = AST {
                with: None,
                r#type: "update".to_string(),
                options: None,
                distinct: None,
                columns: None,
                from: None,
                r#where: None,
                groupby: None,
                having: None,
                orderby: None,
                limit: None,
                table: Some(vec![self.parse_table(&table.relation)?]),
                values: None,
                set: Some(
                    assignments
                        .iter()
                        .map(|ass| {
                            Set {
                                column: ass.id.last().map(|i| i.value.clone()).unwrap_or_default(),
                                value: self.parse_value_from_expr(&ass.value),
                            }
                        })
                        .collect(),
                ),
            };

            if let Some(expr) = selection {
                if let Some(where_expr) = self.parse_expr(expr) {
                    ast.r#where = Some(where_expr);
                }
            }

            Ok(ast)
        } else {
            Err("Not an UPDATE statement".to_string())
        }
    }

    fn parse_delete(&self, stmt: &sqlparser::ast::Statement) -> Result<AST, String> {
        if let sqlparser::ast::Statement::Delete {
            from,
            using: _,
            selection,
            ..
        } = stmt
        {
            let mut ast = AST {
                with: None,
                r#type: "delete".to_string(),
                options: None,
                distinct: None,
                columns: None,
                from: Some(
                    vec![self.parse_from_table(from)?],
                ),
                r#where: None,
                groupby: None,
                having: None,
                orderby: None,
                limit: None,
                table: None,
                values: None,
                set: None,
            };

            if let Some(expr) = selection {
                if let Some(where_expr) = self.parse_expr(expr) {
                    ast.r#where = Some(where_expr);
                }
            }

            Ok(ast)
        } else {
            Err("Not a DELETE statement".to_string())
        }
    }

    pub fn sqlify(&self, _ast: &AST) -> Result<String, String> {
        // TODO: Implement conversion from AST back to SQL
        Err("sqlify not yet implemented".to_string())
    }

    pub fn table_list(&self, query: &str) -> Result<Vec<String>, String> {
        let ast = self.astify(query)?;
        let mut tables = Vec::new();

        match ast.r#type.as_str() {
            "select" | "delete" => {
                if let Some(from) = ast.from {
                    for table in from {
                        let db = table.db.as_deref().unwrap_or("null");
                        tables.push(format!("{}::{}::{}", ast.r#type, db, table.table));
                    }
                }
            }
            "insert" | "update" => {
                if let Some(table_vec) = ast.table {
                    for table in table_vec {
                        let db = table.db.as_deref().unwrap_or("null");
                        tables.push(format!("{}::{}::{}", ast.r#type, db, table.table));
                    }
                }
            }
            _ => {}
        }

        Ok(tables)
    }

    pub fn column_list(&self, query: &str) -> Result<Vec<String>, String> {
        let ast = self.astify(query)?;
        let mut columns = Vec::new();

        if let Some(cols) = ast.columns {
            match cols {
                Columns::Star(_) => {
                    columns.push(format!("{}::.*::.*", ast.r#type));
                }
                Columns::List(select_cols) => {
                    for select_col in select_cols {
                        if let Expr::Column(col) = select_col.expr {
                            let table = col.table.as_deref().unwrap_or("null");
                            columns.push(format!("{}::{}::{}", ast.r#type, table, col.column));
                        }
                    }
                }
            }
        }

        Ok(columns)
    }

    pub fn parse(&self, query: &str) -> Result<ParseResult, String> {
        let ast = self.astify(query)?;
        let table_list = self.table_list(query)?;
        let column_list = self.column_list(query)?;

        Ok(ParseResult {
            ast,
            table_list,
            column_list,
        })
    }
}

impl Default for AST {
    fn default() -> Self {
        AST {
            with: None,
            r#type: "select".to_string(),
            options: None,
            distinct: None,
            columns: None,
            from: None,
            r#where: None,
            groupby: None,
            having: None,
            orderby: None,
            limit: None,
            table: None,
            values: None,
            set: None,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ParseResult {
    pub ast: AST,
    pub table_list: Vec<String>,
    pub column_list: Vec<String>,
}


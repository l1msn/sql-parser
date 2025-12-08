mod modules;

use wasm_bindgen::prelude::*;
use crate::modules::parser::Parser;
use crate::modules::types::AST;
use serde_json;

#[wasm_bindgen]
pub struct SqlParser {
    parser: Parser,
}

#[wasm_bindgen]
impl SqlParser {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            parser: Parser::new(),
        }
    }

    #[wasm_bindgen]
    pub fn astify(&self, query: &str) -> Result<String, String> {
        let ast = self.parser.astify(query)?;
        serde_json::to_string(&ast).map_err(|e| e.to_string())
    }

    #[wasm_bindgen]
    pub fn sqlify(&self, ast_json: &str) -> Result<String, String> {
        let ast: AST = serde_json::from_str(ast_json)
            .map_err(|e| format!("Failed to parse AST: {}", e))?;
        self.parser.sqlify(&ast)
    }

    #[wasm_bindgen]
    pub fn table_list(&self, query: &str) -> Result<String, String> {
        let tables = self.parser.table_list(query)?;
        serde_json::to_string(&tables).map_err(|e| e.to_string())
    }

    #[wasm_bindgen]
    pub fn column_list(&self, query: &str) -> Result<String, String> {
        let columns = self.parser.column_list(query)?;
        serde_json::to_string(&columns).map_err(|e| e.to_string())
    }

    #[wasm_bindgen]
    pub fn parse(&self, query: &str) -> Result<String, String> {
        let result = self.parser.parse(query)?;
        serde_json::to_string(&result).map_err(|e| e.to_string())
    }
}

// Legacy function for backward compatibility
#[wasm_bindgen]
pub fn parse_sql(input: &str) -> String {
    let parser = Parser::new();
    match parser.astify(input) {
        Ok(ast) => serde_json::to_string(&ast).unwrap_or_else(|_| "{}".to_string()),
        Err(e) => format!(r#"{{"error": "{}"}}"#, e),
    }
}

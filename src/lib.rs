mod modules;

use wasm_bindgen::prelude::*;
use crate::modules::parser;

#[wasm_bindgen]
pub fn parse_sql(input: &str) -> String {
    let ast = parser::parse(input);
    
    return ast.to_string();
}

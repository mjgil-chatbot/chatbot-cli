pub mod types;

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct ToolSchema {
    pub name: String,
    pub description: String,
    pub options_schema: Schema,
    pub result_schema: Schema,
}

#[derive(Debug, Clone, Serialize)]
pub struct Schema {
    pub type_name: String,
    pub fields: Vec<SchemaField>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SchemaField {
    pub name: String,
    pub field_type: String,
    pub optional: bool,
    pub description: String,
}

pub struct SchemaGenerator;

impl SchemaGenerator {
    pub fn generate_all_schemas() -> Vec<ToolSchema> {
        vec![]
    }
}

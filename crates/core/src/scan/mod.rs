//! The desktop scan format (port of packages/core/scan): the scan file schema, converting scan
//! records to imports, growth between scans, and the scan database's tables.

pub mod convert;
pub mod db_schema;
pub mod growth;
pub mod schema;

#[cfg(test)]
mod tests;

mod app;
mod categories;
pub mod config;
mod demo;
pub mod http;
pub mod routes;
#[path = "../database/seeders/mod.rs"]
mod seeders;
pub mod testing;

pub use app::{configure, create};

//! Stores conceptual graphs in a hierarchy ordered by how much they say,
//! and answers a graph with the stored graphs that say all of it.
//!
//! It follows Levinson's Method VI (`theory.pdf`, §3.2.2 and §4.5). Each
//! concept, relation and graph is stored once, and the level above it
//! refers to it by key. Only the graphs have a hierarchy so far.

mod database;
mod generality;
mod hierarchy;
mod normalized;
mod store;

pub use database::{AssociativeDatabase, Source};
pub use store::GraphKey;

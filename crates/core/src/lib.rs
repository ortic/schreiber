//! Schreiber's project model, with no UI.
//!
//! A project is a binder: a tree of folders and text documents under three
//! fixed roots (the manuscript, research and the trash). Every item carries
//! a synopsis, notes, a label, a status, keywords, a word target and its
//! snapshots. Projects live in a folder (`Name.schreiber/`) of plain files:
//! see [`store`]. [`compile`] turns the manuscript into one document.

pub mod compile;
pub mod model;
pub mod sample;
pub mod store;
pub mod text;

pub use model::{Kind, Label, Node, NodeId, Project, Snapshot, Targets};

/// Errors of the project model and its files.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("no item {0} in the project")]
    NoSuchNode(NodeId),
    #[error("{0}")]
    Invalid(String),
    #[error("{path}: {source}")]
    Io {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("{path}: {source}")]
    Json {
        path: std::path::PathBuf,
        source: serde_json::Error,
    },
}

pub type Result<T> = std::result::Result<T, Error>;

//! In-memory fakes of the ports (ver §5), each run through its port's contract suite.

pub mod clock;
pub mod compiler;
pub mod hasher;
pub mod library_files;
pub mod library_indexer;
pub mod name_resolver;
pub mod project_model;
pub mod repo_probe;
pub mod source_tree;
pub mod summary_store;
pub mod syntax_indexer;

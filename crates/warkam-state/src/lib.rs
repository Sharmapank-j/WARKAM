//! Durable Execution Engine (35) and Transactional State Engine (36).

pub mod store;

pub use store::{
    default_storage_adapters, EventStore, SnapshotRecord, StorageAdapterDescriptor, TaskStateStore,
};

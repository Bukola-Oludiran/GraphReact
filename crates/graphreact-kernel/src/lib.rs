//! A durable, actor-style kernel for GraphReact.
//!
//! One append-only log is the source of truth for both the work and the
//! structure. See `docs/kernel/` for the design and the decisions behind
//! this slice.

pub mod changeset;
pub mod structure;

pub use changeset::{apply_ops, plan, Changeset, Op, Plan, PlanError};
pub use structure::{
    Contract, EdgeSpec, EmitDenied, NodeSpec, Structure, StructureError, ValidationError,
};

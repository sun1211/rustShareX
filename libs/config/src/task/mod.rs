//! `TaskSettings` logic: effective settings, defaults sections, save cleanup (R2-03).

pub mod effective;

pub use effective::{
    DataType, apply_default_sections, cleanup_for_save, create_task_settings, destination_for_data_type,
    is_using_default_settings, resolve_effective_task_settings,
};

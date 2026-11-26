//! Path rules, folder variables, the personal-folder precedence and system policies (R2-04). All pure: the file system
//! is injected through [`PersonalFolderFs`].

pub mod folders;
pub mod path_api;
pub mod personal_folder;
pub mod policies;

pub use folders::{VariableContext, expand_folder_variables, get_absolute_path};
pub use path_api::PathApi;
pub use personal_folder::{
    FolderMode, FolderRequest, FolderResolution, PersonalFolderEnv, PersonalFolderFs,
    default_personal_folder, migrate_legacy_personal_path_config, resolve_personal_folder,
    write_personal_path_config,
};
pub use policies::{Policies, PolicyLayer, merge_policy_layers, parse_policy_json, read_policies};

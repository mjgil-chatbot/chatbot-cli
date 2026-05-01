use std::path::{Path, PathBuf};

pub(super) fn permission_profile_allows_dangerous_shell(permission_profile: &str) -> bool {
    matches!(
        permission_profile.trim().to_ascii_lowercase().as_str(),
        "full-access" | "full_access" | "full" | "danger-full-access" | "danger_full_access"
    )
}

pub(super) fn normalize_tool_arguments(
    tool_name: &str,
    arguments: &mut serde_json::Value,
    workspace_root: &Path,
) {
    match tool_name {
        "ReadFile" | "WriteFile" | "StrReplace" | "ListDir" | "Grep" => {
            absolutize_argument_field(arguments, "path", workspace_root);
        }
        "Shell" => {
            absolutize_argument_field(arguments, "cwd", workspace_root);
            ensure_argument_field(arguments, "cwd", workspace_root);
        }
        "Glob" => {
            absolutize_argument_field(arguments, "base_path", workspace_root);
            ensure_argument_field(arguments, "base_path", workspace_root);
        }
        "GitStatus" | "GitDiff" | "RunTests" => {
            absolutize_argument_field(arguments, "path", workspace_root);
            ensure_argument_field(arguments, "path", workspace_root);
        }
        _ => {}
    }
}

fn absolutize_argument_field(
    arguments: &mut serde_json::Value,
    field: &str,
    workspace_root: &Path,
) {
    let Some(object) = arguments.as_object_mut() else {
        return;
    };
    let Some(value) = object.get_mut(field) else {
        return;
    };
    let Some(path) = value.as_str() else {
        return;
    };
    let path = PathBuf::from(path);
    if path.is_relative() {
        *value =
            serde_json::Value::String(workspace_root.join(path).to_string_lossy().into_owned());
    }
}

fn ensure_argument_field(arguments: &mut serde_json::Value, field: &str, workspace_root: &Path) {
    let Some(object) = arguments.as_object_mut() else {
        return;
    };
    object.entry(field.to_string()).or_insert_with(|| {
        serde_json::Value::String(workspace_root.to_string_lossy().into_owned())
    });
}

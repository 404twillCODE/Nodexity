//! Which server versions the installed Java can run, so pickers do not default to one that cannot start.
use crate::api;
use serde_json::json;
use std::collections::HashMap;

/// Version to the Java it needs, only for those this computer's Java is too old for.
pub type Needs = HashMap<String, u32>;

pub async fn needs(kind: &str, versions: &[String]) -> Needs {
    api::call("java_needs", json!({ "kind": kind, "versions": versions })).await.unwrap_or_default()
}

/// The newest version that can run here, else the newest.
pub fn best(versions: &[String], needs: &Needs) -> Option<String> {
    versions.iter().find(|v| !needs.contains_key(*v)).or_else(|| versions.first()).cloned()
}

pub fn label(version: &str, needs: &Needs) -> String {
    match needs.get(version) {
        Some(java) => format!("{version} (needs Java {java})"),
        None => version.to_string(),
    }
}

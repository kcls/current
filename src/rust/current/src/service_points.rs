//! Where incidents and shift-note entries may be filed: library service
//! points, units whose type is a building, mobile or online service the
//! library runs. Decided by the type's presence and operator (odo 017;
//! odo's docs/tech-docs/org-unit-types.md), never by its name.
//!
//! The UI offers only these units in its pickers; this is the guarantee
//! behind that convenience.

use odo_client::error::{LocalError, LocalResult};
use sea_orm::prelude::Uuid;
use serde_json::Value;

use crate::AppState;

/// Whether an odo-org unit type is a library service point. None when the
/// type says neither way.
///
/// An odo older than 017 has no presence or operator, so this falls back
/// to its can_have_staff, which gave the same answer for every type odo
/// seeded. Drop the fallback once every site runs odo 017 or later.
pub fn is_library_service_point(unit_type: &Value) -> Option<bool> {
    match (unit_type["presence"].as_str(), unit_type["operator"].as_str()) {
        (Some(presence), Some(operator)) => {
            Some(matches!(presence, "building" | "mobile" | "online") && operator == "library")
        }
        _ => unit_type["can_have_staff"].as_bool(),
    }
}

/// Refuse a unit (odo-org's `org_unit` object, with its `unit_type`)
/// that is not a library service point. A type that says neither way
/// passes.
pub fn require_service_point(unit: &Value) -> LocalResult<()> {
    if is_library_service_point(&unit["unit_type"]) == Some(false) {
        let label = unit["label"].as_str().unwrap_or("that location");
        let kind = unit["unit_type"]["label"].as_str().unwrap_or("location");
        return Err(LocalError::invalid_input(format!(
            "{label} is a {kind}, not a place the library serves from: \
             choose a branch, bookmobile or online service"
        )));
    }
    Ok(())
}

/// [`require_service_point`] for a unit looked up by uuid. Best-effort on
/// a lookup failure: if odo-org cannot be reached the write is allowed
/// rather than blocked on a transient outage, since the caller's scope
/// check has already run.
pub async fn require_service_point_by_uuid(state: &AppState, org_unit: Uuid) -> LocalResult<()> {
    let Ok(detail) = state.org_client.get_unit_detail_by_uuid(&org_unit).await else {
        return Ok(());
    };
    // odo-org nests the unit under `org_unit`, alongside addresses/hours.
    require_service_point(&detail["org_unit"])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn library_run_buildings_vehicles_and_online_services_are_service_points() {
        for presence in ["building", "mobile", "online"] {
            let t = json!({"presence": presence, "operator": "library"});
            assert_eq!(is_library_service_point(&t), Some(true), "{presence}");
            let t = json!({"presence": presence, "operator": "partner"});
            assert_eq!(is_library_service_point(&t), Some(false), "{presence}");
        }
        for presence in ["device", "grouping"] {
            let t = json!({"presence": presence, "operator": "library"});
            assert_eq!(is_library_service_point(&t), Some(false), "{presence}");
        }
    }

    #[test]
    fn an_older_odo_falls_back_to_can_have_staff() {
        assert_eq!(is_library_service_point(&json!({"can_have_staff": true})), Some(true));
        assert_eq!(is_library_service_point(&json!({"can_have_staff": false})), Some(false));
        assert_eq!(is_library_service_point(&json!({})), None);
        // Presence and operator win over the flag where both are present.
        let t = json!({"presence": "grouping", "operator": "library", "can_have_staff": true});
        assert_eq!(is_library_service_point(&t), Some(false));
    }

    #[test]
    fn refusals_name_the_unit_and_its_type() {
        let locker = json!({
            "label": "Main Street Locker",
            "unit_type": {"label": "Locker", "presence": "device", "operator": "library"},
        });
        let err = require_service_point(&locker).unwrap_err().to_string();
        assert!(err.contains("Main Street Locker is a Locker"), "{err}");

        let branch = json!({
            "label": "Main Street Branch",
            "unit_type": {"label": "Branch", "presence": "building", "operator": "library"},
        });
        assert!(require_service_point(&branch).is_ok());
        // A unit odo-org did not describe passes rather than blocks.
        assert!(require_service_point(&Value::Null).is_ok());
    }
}

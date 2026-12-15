use axum::Json;
use axum::extract::State;
use odo_client::context::RequestContext;
use odo_client::error::{ApiResult, LocalError, LocalResult};
use sea_orm::prelude::*;
use sea_orm::sea_query::Expr;
use sea_orm::{
    ActiveValue, Condition, ExprTrait, Order, PaginatorTrait, QueryOrder, QuerySelect, Set,
    TransactionTrait,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use utoipa::ToSchema;

use crate::AppState;
use crate::entity::{
    activity_log, attachments, external_link, external_link_type, incident_links, incident_review,
    incident_template_map, incidents, involved_parties, patron_ban, patrons, sub_locations,
};
use crate::review::{self, ReviewActionFlags};
use crate::service_points;
use crate::settings::{self, MoveReviewMode};

// ---------------------------------------------------------------------------
// Request / response types
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, Default, ToSchema)]
pub struct IncidentGetOptions {
    #[serde(default)]
    pub with_involved_parties: bool,
    #[serde(default)]
    pub with_external_links: bool,
    #[serde(default)]
    pub with_attachments: bool,
    #[serde(default)]
    pub with_linked_incidents: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct GetIncidentRequest {
    pub id: i32,
    #[serde(default)]
    pub options: Option<IncidentGetOptions>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct InvolvedPartyResponse {
    pub id: i32,
    pub patron_id: Option<i32>,
    pub staff_id: Option<Uuid>,
    pub is_unknown_patron: Option<bool>,
    pub party_type: String,
    pub role: Option<String>,
    pub notes: Option<String>,
    pub patron_display_name: Option<String>,
    pub staff_display_name: Option<String>,
    /// Populated for `party_type = "external"` rows (the schema's check
    /// constraint requires it). The legacy read path silently dropped this
    /// — the UI's external-party display logic was relying on a field
    /// the server never sent.
    pub external_name: Option<String>,
    pub external_contact: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ExternalLinkResponse {
    pub id: i32,
    pub incident: Option<i32>,
    pub url: String,
    pub title: String,
    pub link_type: Option<i32>,
    pub description: Option<String>,
    pub restricted_access: bool,
    pub added_by: Option<Uuid>,
    pub added_at: chrono::DateTime<chrono::FixedOffset>,
    pub link_type_label: Option<String>,
    pub link_type_description: Option<String>,
    pub link_type_display_order: Option<i32>,
}

/// `incident_links.link_type` values this service writes. The table's check
/// constraint also allows `duplicate` and `pattern`, which nothing creates.
pub const LINK_TYPE_RELATED: &str = "related";
pub const LINK_TYPE_FOLLOWUP: &str = "followup";

/// Which end of the link the viewed incident sits on. A link's
/// `incident_id` is the newer incident, `linked_incident_id` the one it
/// refers back to.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum LinkDirection {
    /// The viewed incident refers back to this one (e.g. it is a
    /// follow-up of it).
    References,
    /// This one refers back to the viewed incident (e.g. it is a
    /// follow-up created from it).
    ReferencedBy,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LinkedIncidentResponse {
    pub incident_id: i32,
    /// `related` or `followup`.
    pub link_type: String,
    pub direction: LinkDirection,
    pub title: String,
    pub org_unit: Uuid,
    pub occurred_at: chrono::DateTime<chrono::FixedOffset>,
    pub resolved_at: Option<chrono::DateTime<chrono::FixedOffset>>,
    pub created_at: Option<chrono::DateTime<chrono::FixedOffset>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct IncidentResponse {
    pub id: i32,
    pub org_unit: Uuid,
    pub sub_location: Option<i32>,
    pub title: String,
    pub description: Option<String>,
    pub metadata: Option<serde_json::Value>,
    pub custom_fields: Option<serde_json::Value>,
    pub ai_analysis: Option<serde_json::Value>,
    pub emergency_capture: Option<bool>,
    pub called_emergency: Option<bool>,
    pub created_by: Uuid,
    pub resolved_by: Option<Uuid>,
    pub created_at: Option<chrono::DateTime<chrono::FixedOffset>>,
    pub occurred_at: chrono::DateTime<chrono::FixedOffset>,
    pub updated_at: Option<chrono::DateTime<chrono::FixedOffset>>,
    pub resolved_at: Option<chrono::DateTime<chrono::FixedOffset>>,
    pub deleted_at: Option<chrono::DateTime<chrono::FixedOffset>>,

    // Joined / derived fields
    pub created_by_name: Option<String>,
    pub sub_location_name: Option<String>,
    pub code: Option<String>,
    pub label: Option<String>,
    pub org_address_line1: Option<String>,
    pub org_address_line2: Option<String>,
    pub org_city: Option<String>,
    pub org_state: Option<String>,
    pub org_postal_code: Option<String>,
    pub template_ids: Vec<i32>,

    // Review state
    pub creator_level: i32,
    pub user_review_level: i32,
    pub is_final_review: bool,
    pub can_review: bool,

    /// Set when this incident is a follow-up: the id of the incident it
    /// was created from. Follow-ups never carry bans or trespasses.
    pub followup_of: Option<i32>,

    // Optional includes
    #[serde(skip_serializing_if = "Option::is_none")]
    pub involved_parties: Option<Vec<InvolvedPartyResponse>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub external_links: Option<Vec<ExternalLinkResponse>>,
    /// Attachments bound to this incident, decorated with file
    /// metadata fetched from odo-asset. Returned when
    /// `options.with_attachments = true`. None means the caller didn't
    /// ask, not that there are no attachments.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<AttachmentResponse>>,
    /// Incidents linked to this one in either direction, oldest
    /// occurrence first. Deleted incidents and those at org units the
    /// caller cannot read are left out. Returned when
    /// `options.with_linked_incidents = true`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub linked_incidents: Option<Vec<LinkedIncidentResponse>>,
}

// ---------------------------------------------------------------------------
// Handler
// ---------------------------------------------------------------------------

#[utoipa::path(
    post,
    path = "/api/v1/current/incident/get",
    request_body = GetIncidentRequest,
    responses((status = 200, body = IncidentResponse, description = "Incident detail")),
    security(("bearer" = [])),
    tag = "incidents"
)]
pub async fn get_incident(
    State(state): State<Arc<AppState>>,
    Json(params): Json<GetIncidentRequest>,
) -> ApiResult<Json<IncidentResponse>> {
    let user_id = RequestContext::user_uuid().ok_or(LocalError::unauthenticated())?;

    let options = params.options.unwrap_or_default();

    let incident = load_incident(&state.db, params.id).await?;

    state
        .auth_client
        .permission_required_uuid("current.incident.read", Some(&incident.org_unit))
        .await?;

    let created_by_name = fetch_user_display_name(&state, incident.created_by).await;
    let org_info = fetch_org_info(&state, incident.org_unit).await;
    let sub_location_name = match incident.sub_location {
        Some(id) => sub_locations::Entity::find_by_id(id)
            .one(&state.db)
            .await?
            .map(|s| s.label),
        None => None,
    };
    let template_ids = load_template_ids(&state.db, incident.id).await?;
    let review_state = compute_review_state(&state, &incident, user_id).await?;

    let involved = if options.with_involved_parties {
        Some(load_involved_parties(&state, incident.id).await?)
    } else {
        None
    };

    let external = if options.with_external_links {
        Some(load_external_links(&state.db, incident.id).await?)
    } else {
        None
    };

    let attachments = if options.with_attachments {
        Some(load_incident_attachments(&state, incident.id).await?)
    } else {
        None
    };

    let followup_of = followup_source_id(&state.db, incident.id).await?;

    let linked_incidents = if options.with_linked_incidents {
        Some(load_linked_incidents(&state, &incident).await?)
    } else {
        None
    };

    // Flatten the optional org address into the response's five
    // address fields. None means the org-unit lookup returned no
    // address — leave every component null.
    let (line1, line2, city, state_province, postal_code) = match org_info.address {
        Some(a) => (a.line1, a.line2, a.city, a.state, a.postal_code),
        None => (None, None, None, None, None),
    };

    Ok(Json(IncidentResponse {
        id: incident.id,
        org_unit: incident.org_unit,
        sub_location: incident.sub_location,
        title: incident.title,
        description: incident.description,
        metadata: incident.metadata,
        custom_fields: incident.custom_fields,
        ai_analysis: incident.ai_analysis,
        emergency_capture: incident.emergency_capture,
        called_emergency: incident.called_emergency,
        created_by: incident.created_by,
        resolved_by: incident.resolved_by,
        created_at: incident.created_at,
        occurred_at: incident.occurred_at,
        updated_at: incident.updated_at,
        resolved_at: incident.resolved_at,
        deleted_at: incident.deleted_at,
        created_by_name,
        sub_location_name,
        code: org_info.code,
        label: org_info.label,
        org_address_line1: line1,
        org_address_line2: line2,
        org_city: city,
        org_state: state_province,
        org_postal_code: postal_code,
        template_ids,
        creator_level: review_state.creator_level,
        user_review_level: review_state.user_review_level,
        is_final_review: review_state.is_final_review,
        can_review: review_state.can_review,
        followup_of,
        involved_parties: involved,
        external_links: external,
        attachments,
        linked_incidents,
    }))
}

// ---------------------------------------------------------------------------
// Loaders
// ---------------------------------------------------------------------------

async fn load_incident(db: &DatabaseConnection, incident_id: i32) -> LocalResult<incidents::Model> {
    incidents::Entity::find_by_id(incident_id)
        .filter(incidents::Column::DeletedAt.is_null())
        .one(db)
        .await?
        .ok_or_else(|| LocalError::not_found("incident"))
}

/// The incident this one is a follow-up of, if any.
async fn followup_source_id<C: ConnectionTrait>(
    db: &C,
    incident_id: i32,
) -> LocalResult<Option<i32>> {
    Ok(incident_links::Entity::find()
        .filter(incident_links::Column::IncidentId.eq(incident_id))
        .filter(incident_links::Column::LinkType.eq(LINK_TYPE_FOLLOWUP))
        .one(db)
        .await?
        .map(|l| l.linked_incident_id))
}

/// Bans and trespasses are never attached to a follow-up incident; the
/// ban endpoints call this for any incident they are about to tie a ban
/// action to.
pub async fn ensure_not_followup<C: ConnectionTrait>(db: &C, incident_id: i32) -> LocalResult<()> {
    if followup_source_id(db, incident_id).await?.is_some() {
        return Err(LocalError::invalid_input(format!(
            "incident {incident_id} is a follow-up; bans and trespasses cannot be attached to it"
        )));
    }
    Ok(())
}

async fn load_linked_incidents(
    state: &AppState,
    incident: &incidents::Model,
) -> LocalResult<Vec<LinkedIncidentResponse>> {
    let links = incident_links::Entity::find()
        .filter(
            Condition::any()
                .add(incident_links::Column::IncidentId.eq(incident.id))
                .add(incident_links::Column::LinkedIncidentId.eq(incident.id)),
        )
        .all(&state.db)
        .await?;
    if links.is_empty() {
        return Ok(Vec::new());
    }

    let other_ids: Vec<i32> = links
        .iter()
        .map(|l| {
            if l.incident_id == incident.id {
                l.linked_incident_id
            } else {
                l.incident_id
            }
        })
        .collect();
    let others: HashMap<i32, incidents::Model> = incidents::Entity::find()
        .filter(incidents::Column::Id.is_in(other_ids))
        .filter(incidents::Column::DeletedAt.is_null())
        .all(&state.db)
        .await?
        .into_iter()
        .map(|i| (i.id, i))
        .collect();

    // The caller already passed the read check at this incident's org.
    let other_orgs: Vec<Uuid> = others.values().map(|i| i.org_unit).collect();
    let readable = readable_org_units(state, &other_orgs, &[incident.org_unit]).await?;

    let mut result: Vec<LinkedIncidentResponse> = links
        .into_iter()
        .filter_map(|l| {
            let (other_id, direction) = if l.incident_id == incident.id {
                (l.linked_incident_id, LinkDirection::References)
            } else {
                (l.incident_id, LinkDirection::ReferencedBy)
            };
            let other = others.get(&other_id)?;
            if !readable.contains(&other.org_unit) {
                return None;
            }
            Some(LinkedIncidentResponse {
                incident_id: other.id,
                link_type: l.link_type,
                direction,
                title: other.title.clone(),
                org_unit: other.org_unit,
                occurred_at: other.occurred_at,
                resolved_at: other.resolved_at,
                created_at: other.created_at,
            })
        })
        .collect();
    result.sort_by_key(|r| (r.occurred_at, r.incident_id));
    Ok(result)
}

/// The subset of `orgs` where the caller may read incidents. Related
/// incidents can sit at other org units than the one being viewed, so
/// links are filtered through this. `known_readable` orgs skip the check.
async fn readable_org_units(
    state: &AppState,
    orgs: &[Uuid],
    known_readable: &[Uuid],
) -> LocalResult<HashSet<Uuid>> {
    let mut readable: HashSet<Uuid> = known_readable.iter().copied().collect();
    let mut denied: HashSet<Uuid> = HashSet::new();
    for &org in orgs {
        if readable.contains(&org) || denied.contains(&org) {
            continue;
        }
        let ok = state
            .auth_client
            .user_has_permission_uuid("current.incident.read", Some(&org))
            .await?;
        if ok {
            readable.insert(org);
        } else {
            denied.insert(org);
        }
    }
    Ok(readable)
}

/// Per-incident link counts for the search list.
#[derive(Debug, Default)]
struct LinkSummary {
    followup_of: Option<i32>,
    followup_count: u32,
    related_count: u32,
}

/// Link summaries for a page of search rows. Links to deleted incidents or
/// to incidents at org units the caller cannot read are not counted, the
/// same rule `load_linked_incidents` applies on the detail page.
async fn load_link_summaries(
    state: &AppState,
    rows: &[incidents::Model],
) -> LocalResult<HashMap<i32, LinkSummary>> {
    let ids: HashSet<i32> = rows.iter().map(|r| r.id).collect();
    if ids.is_empty() {
        return Ok(HashMap::new());
    }

    let links = incident_links::Entity::find()
        .filter(
            Condition::any()
                .add(incident_links::Column::IncidentId.is_in(ids.iter().copied()))
                .add(incident_links::Column::LinkedIncidentId.is_in(ids.iter().copied())),
        )
        .all(&state.db)
        .await?;
    if links.is_empty() {
        return Ok(HashMap::new());
    }

    let endpoint_ids: HashSet<i32> = links
        .iter()
        .flat_map(|l| [l.incident_id, l.linked_incident_id])
        .collect();
    let live_orgs: HashMap<i32, Uuid> = incidents::Entity::find()
        .filter(incidents::Column::Id.is_in(endpoint_ids))
        .filter(incidents::Column::DeletedAt.is_null())
        .all(&state.db)
        .await?
        .into_iter()
        .map(|i| (i.id, i.org_unit))
        .collect();
    // Search already checked read access over the rows' own org units.
    let link_orgs: Vec<Uuid> = live_orgs.values().copied().collect();
    let row_orgs: Vec<Uuid> = rows.iter().map(|r| r.org_unit).collect();
    let readable = readable_org_units(state, &link_orgs, &row_orgs).await?;
    let visible = |id: i32| live_orgs.get(&id).is_some_and(|org| readable.contains(org));

    let mut summaries: HashMap<i32, LinkSummary> = HashMap::new();
    // Both ends of a link can be on the page, so each end is handled on
    // its own rather than as either/or.
    for l in &links {
        if ids.contains(&l.incident_id) && visible(l.linked_incident_id) {
            let s = summaries.entry(l.incident_id).or_default();
            if l.link_type == LINK_TYPE_FOLLOWUP {
                s.followup_of = Some(l.linked_incident_id);
            } else {
                s.related_count += 1;
            }
        }
        if ids.contains(&l.linked_incident_id) && visible(l.incident_id) {
            let s = summaries.entry(l.linked_incident_id).or_default();
            if l.link_type == LINK_TYPE_FOLLOWUP {
                s.followup_count += 1;
            } else {
                s.related_count += 1;
            }
        }
    }
    Ok(summaries)
}

async fn load_template_ids(db: &DatabaseConnection, incident_id: i32) -> LocalResult<Vec<i32>> {
    let rows = incident_template_map::Entity::find()
        .filter(incident_template_map::Column::Incident.eq(incident_id))
        .all(db)
        .await?;
    Ok(rows.into_iter().map(|r| r.template).collect())
}

async fn load_involved_parties(
    state: &AppState,
    incident_id: i32,
) -> LocalResult<Vec<InvolvedPartyResponse>> {
    use crate::entity::patrons;
    use std::collections::{HashMap, HashSet};

    let parties = involved_parties::Entity::find()
        .filter(involved_parties::Column::IncidentId.eq(incident_id))
        .all(&state.db)
        .await?;

    // Batch-load referenced patrons in one query rather than per-party.
    let patron_ids: Vec<i32> = parties.iter().filter_map(|p| p.patron_id).collect();
    let patrons: HashMap<i32, patrons::Model> = if patron_ids.is_empty() {
        HashMap::new()
    } else {
        patrons::Entity::find()
            .filter(patrons::Column::Id.is_in(patron_ids))
            .filter(patrons::Column::DeletedAt.is_null())
            .all(&state.db)
            .await?
            .into_iter()
            .map(|p| (p.id, p))
            .collect()
    };

    // Resolve each distinct staff_id once via odo-auth. Best-effort: an
    // unreachable user just leaves staff_display_name as None for that party.
    let staff_ids: HashSet<Uuid> = parties.iter().filter_map(|p| p.staff_id).collect();
    let mut staff_names: HashMap<Uuid, String> = HashMap::with_capacity(staff_ids.len());
    for staff_id in staff_ids {
        if let Some(name) = fetch_user_display_name(state, staff_id).await {
            staff_names.insert(staff_id, name);
        }
    }

    let result = parties
        .into_iter()
        .map(|party| {
            let patron = party.patron_id.and_then(|id| patrons.get(&id));
            let staff_display_name = party.staff_id.and_then(|id| staff_names.get(&id).cloned());
            InvolvedPartyResponse {
                id: party.id,
                patron_id: party.patron_id,
                staff_id: party.staff_id,
                is_unknown_patron: patron.map(|p| p.is_unknown),
                party_type: party.party_type,
                role: party.role,
                notes: party.notes,
                patron_display_name: patron.map(|p| p.display_name.clone()),
                staff_display_name,
                external_name: party.external_name,
                external_contact: party.external_contact,
            }
        })
        .collect();

    Ok(result)
}

/// Map a MIME type to the UI's `category` discriminator. Mirrors the
/// helper of the same name in `bans.rs::category_from_mime`.
fn attachment_category_from_mime(mime: &str) -> &'static str {
    if mime.starts_with("image/") {
        "photo"
    } else if mime.starts_with("video/") {
        "video"
    } else {
        "document"
    }
}

/// Read `incidents.attachments` for this incident and decorate each
/// row with file metadata from odo-asset. Files that have been
/// soft-deleted in odo-asset are silently omitted (mirrors how
/// `bans::load_activity_attachments` already handles the same case).
async fn load_incident_attachments(
    state: &AppState,
    incident_id: i32,
) -> LocalResult<Vec<AttachmentResponse>> {
    use std::collections::HashMap;

    let attach_rows = attachments::Entity::find()
        .filter(attachments::Column::IncidentId.eq(incident_id))
        .all(&state.db)
        .await?;

    let file_upload_ids: Vec<Uuid> = attach_rows
        .iter()
        .filter_map(|a| a.file_upload)
        .collect::<std::collections::HashSet<Uuid>>()
        .into_iter()
        .collect();

    let files: HashMap<Uuid, odo_client::client::FileUploadMetadata> = state
        .asset_client
        .get_files_by_uuid(&file_upload_ids)
        .await?
        .into_iter()
        .map(|f| (f.uuid, f))
        .collect();

    let mut out = Vec::with_capacity(attach_rows.len());
    for a in attach_rows {
        let Some(fu_id) = a.file_upload else { continue };
        let Some(file) = files.get(&fu_id) else {
            continue;
        };
        let mime = file.file_type.as_deref().unwrap_or("");
        out.push(AttachmentResponse {
            id: file.uuid,
            original_name: file.file_name.clone(),
            mime_type: file.file_type.clone(),
            size: file.file_size,
            relative_path: file.relative_path.clone(),
            category: attachment_category_from_mime(mime).to_string(),
        });
    }
    Ok(out)
}

async fn load_external_links(
    db: &DatabaseConnection,
    incident_id: i32,
) -> LocalResult<Vec<ExternalLinkResponse>> {
    let rows = external_link::Entity::find()
        .find_also_related(external_link_type::Entity)
        .filter(external_link::Column::Incident.eq(incident_id))
        .all(db)
        .await?;

    Ok(rows
        .into_iter()
        .map(|(link, link_type)| ExternalLinkResponse {
            id: link.id,
            incident: link.incident,
            url: link.url,
            title: link.title,
            link_type: link.link_type,
            description: link.description,
            restricted_access: link.restricted_access,
            added_by: link.added_by,
            added_at: link.added_at,
            link_type_label: link_type.as_ref().map(|t| t.label.clone()),
            link_type_description: link_type.as_ref().and_then(|t| t.description.clone()),
            link_type_display_order: link_type.as_ref().and_then(|t| t.display_order),
        })
        .collect())
}

// ---------------------------------------------------------------------------
// External-service lookups
// ---------------------------------------------------------------------------

/// Best-effort fetch of a user's display name from odo-auth. Returns None on
/// any failure so a missing/unreachable user doesn't sink the whole request.
async fn fetch_user_display_name(state: &AppState, user_id: Uuid) -> Option<String> {
    let user = state
        .auth_client
        .get_user_by_uuid(&user_id, true)
        .await
        .ok()?;
    user.get("display_name")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

struct OrgInfo {
    code: Option<String>,
    label: Option<String>,
    address: Option<OrgAddress>,
}

struct OrgAddress {
    line1: Option<String>,
    line2: Option<String>,
    city: Option<String>,
    state: Option<String>,
    postal_code: Option<String>,
}

/// Fetch org-unit code/label + the first "physical" address from odo-org.
/// Best-effort: any failure leaves the corresponding fields None.
async fn fetch_org_info(state: &AppState, org_unit: Uuid) -> OrgInfo {
    let Ok(detail) = state.org_client.get_unit_detail_by_uuid(&org_unit).await else {
        return OrgInfo {
            code: None,
            label: None,
            address: None,
        };
    };

    let unit = detail.get("org_unit");
    let code = unit
        .and_then(|u| u.get("code"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let label = unit
        .and_then(|u| u.get("label"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    let address = detail
        .get("addresses")
        .and_then(|v| v.as_array())
        .and_then(|arr| {
            arr.iter()
                .find(|a| a["address_type"].as_str() == Some("physical"))
        })
        .map(|a| OrgAddress {
            line1: a["address_line1"].as_str().map(String::from),
            line2: a["address_line2"].as_str().map(String::from),
            city: a["city"].as_str().map(String::from),
            state: a["state_province"].as_str().map(String::from),
            postal_code: a["postal_code"].as_str().map(String::from),
        });

    OrgInfo {
        code,
        label,
        address,
    }
}

// ---------------------------------------------------------------------------
// Review state
// ---------------------------------------------------------------------------

struct ReviewState {
    creator_level: i32,
    user_review_level: i32,
    is_final_review: bool,
    can_review: bool,
}

async fn compute_review_state(
    state: &AppState,
    incident: &incidents::Model,
    user_id: Uuid,
) -> LocalResult<ReviewState> {
    let creator_level =
        review::creator_level(state, incident.created_by, incident.org_unit).await?;
    let user_review_level = review::reviewer_level(state, incident.org_unit, user_id).await?;
    let is_final_review = review::is_user_final_reviewer(state, incident.org_unit, user_id).await?;
    let can_review =
        review::user_can_review(state, incident, user_id, ReviewActionFlags::default())
            .await
            .unwrap_or(false);

    Ok(ReviewState {
        creator_level,
        user_review_level,
        is_final_review,
        can_review,
    })
}

// ===========================================================================
// Search
// ===========================================================================

const SEARCH_DEFAULT_LIMIT: u64 = 25;
const SEARCH_MAX_LIMIT: u64 = 10_000;

#[derive(Debug, Deserialize, Default, ToSchema)]
pub struct IncidentSearchOptions {
    #[serde(default)]
    pub with_involved_parties: bool,
}

#[derive(Debug, Deserialize, Default, ToSchema)]
pub struct SearchIncidentsRequest {
    /// Text matched against title and description. `#` and an incident id
    /// (`#123`) is a direct lookup instead: it returns that incident alone,
    /// ignoring every other filter, if the caller may read it.
    #[serde(default)]
    pub query: Option<String>,
    #[serde(default)]
    pub org_unit: Option<Uuid>,
    #[serde(default)]
    pub is_resolved: Option<bool>,
    #[serde(default)]
    pub occurred_after: Option<chrono::DateTime<chrono::FixedOffset>>,
    #[serde(default)]
    pub occurred_before: Option<chrono::DateTime<chrono::FixedOffset>>,
    #[serde(default)]
    pub has_active_bans: Option<bool>,
    #[serde(default)]
    pub has_active_trespass: Option<bool>,
    #[serde(default)]
    pub patron: Option<i32>,
    #[serde(default)]
    pub sort_dir: Option<String>,
    #[serde(default)]
    pub sort_by: Option<IncidentSortColumn>,
    #[serde(default)]
    pub sort_incident_date: Option<bool>,
    #[serde(default)]
    pub limit: Option<u64>,
    #[serde(default)]
    pub offset: Option<u64>,
    #[serde(default)]
    pub options: Option<IncidentSearchOptions>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct IncidentSearchRow {
    pub id: i32,
    pub title: String,
    pub description: Option<String>,
    pub org_unit: Uuid,
    pub called_emergency: Option<bool>,
    pub created_at: Option<chrono::DateTime<chrono::FixedOffset>>,
    pub occurred_at: chrono::DateTime<chrono::FixedOffset>,
    pub updated_at: Option<chrono::DateTime<chrono::FixedOffset>>,
    pub resolved_at: Option<chrono::DateTime<chrono::FixedOffset>>,
    pub deleted_at: Option<chrono::DateTime<chrono::FixedOffset>>,
    pub created_by: Uuid,
    pub created_by_name: Option<String>,
    pub org_unit_name: Option<String>,
    /// Set when this incident is a follow-up: the incident it was created
    /// from.
    pub followup_of: Option<i32>,
    /// Follow-ups created from this incident.
    pub followup_count: u32,
    /// Related incidents, in either direction.
    pub related_count: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub involved_parties: Option<Vec<InvolvedPartyResponse>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SearchIncidentsResponse {
    pub incidents: Vec<IncidentSearchRow>,
    pub total_count: u64,
}

#[utoipa::path(
    post,
    path = "/api/v1/current/incident/search",
    request_body = SearchIncidentsRequest,
    responses((status = 200, body = SearchIncidentsResponse, description = "Incident search results")),
    security(("bearer" = [])),
    tag = "incidents"
)]
pub async fn search_incidents(
    State(state): State<Arc<AppState>>,
    Json(params): Json<SearchIncidentsRequest>,
) -> ApiResult<Json<SearchIncidentsResponse>> {
    let limit = std::cmp::min(
        params.limit.unwrap_or(SEARCH_DEFAULT_LIMIT),
        SEARCH_MAX_LIMIT,
    );
    let offset = params.offset.unwrap_or(0);

    let id_query = params
        .query
        .as_deref()
        .map(str::trim)
        .and_then(query_incident_id);

    let (rows, total_count) = if let Some(id) = id_query {
        let found = lookup_incident_by_id(&state, id).await?;
        let total_count = found.len() as u64;
        let rows = found
            .into_iter()
            .skip(offset as usize)
            .take(limit as usize)
            .collect::<Vec<_>>();
        (rows, total_count)
    } else {
        state
            .auth_client
            .permission_required_uuid("current.incident.read", params.org_unit.as_ref())
            .await?;

        // Org-unit filter expands to the unit + all descendants via odo-org.
        let org_scope = match params.org_unit {
            Some(id) => Some(state.org_client.descendant_uuids(&id).await?),
            None => None,
        };

        let base_filters = build_filters(&params, org_scope.as_deref())?;
        let total_count = run_count(&state.db, &base_filters).await?;
        let rows = run_search(&state.db, &base_filters, &params, limit, offset).await?;
        (rows, total_count)
    };

    let (creator_names, org_names) = fetch_display_names(&state, &rows).await;
    let mut link_summaries = load_link_summaries(&state, &rows).await?;

    let involved_by_incident = if params
        .options
        .as_ref()
        .map(|o| o.with_involved_parties)
        .unwrap_or(false)
        && !rows.is_empty()
    {
        let ids: Vec<i32> = rows.iter().map(|r| r.id).collect();
        load_involved_parties_batch(&state, &ids).await?
    } else {
        HashMap::new()
    };

    let with_parties = params
        .options
        .as_ref()
        .map(|o| o.with_involved_parties)
        .unwrap_or(false);

    let incidents = rows
        .into_iter()
        .map(|m| {
            let links = link_summaries.remove(&m.id).unwrap_or_default();
            IncidentSearchRow {
                id: m.id,
                title: m.title,
                description: m.description,
                org_unit: m.org_unit,
                called_emergency: m.called_emergency,
                created_at: m.created_at,
                occurred_at: m.occurred_at,
                updated_at: m.updated_at,
                resolved_at: m.resolved_at,
                deleted_at: m.deleted_at,
                created_by: m.created_by,
                created_by_name: creator_names.get(&m.created_by).cloned(),
                org_unit_name: org_names.get(&m.org_unit).cloned(),
                followup_of: links.followup_of,
                followup_count: links.followup_count,
                related_count: links.related_count,
                involved_parties: if with_parties {
                    Some(involved_by_incident.get(&m.id).cloned().unwrap_or_default())
                } else {
                    None
                },
            }
        })
        .collect();

    Ok(Json(SearchIncidentsResponse {
        incidents,
        total_count,
    }))
}

// ---------------------------------------------------------------------------
// Search helpers
// ---------------------------------------------------------------------------

/// Collected filter expressions ready to be applied to either a `find()` or
/// `count()` query. Built once and used twice.
struct SearchFilters {
    exprs: Vec<sea_orm::sea_query::SimpleExpr>,
}

/// The incident id a search query names, if it is one: `#` and digits, the
/// way the UI labels incidents ("Incident #123"). Bare digits stay a text
/// search, so numbers in titles and descriptions remain findable.
fn query_incident_id(query: &str) -> Option<i32> {
    let digits = query.strip_prefix('#')?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// Search's direct id lookup: the named incident, regardless of every other
/// search filter, when it exists and the caller may read it at its own
/// location (the same check as `incident/get`). An incident the caller
/// cannot read is reported as not found, so the lookup reveals nothing.
async fn lookup_incident_by_id(state: &AppState, id: i32) -> LocalResult<Vec<incidents::Model>> {
    let Some(incident) = incidents::Entity::find_by_id(id)
        .filter(incidents::Column::DeletedAt.is_null())
        .one(&state.db)
        .await?
    else {
        return Ok(Vec::new());
    };
    let readable = state
        .auth_client
        .user_has_permission_uuid("current.incident.read", Some(&incident.org_unit))
        .await?;
    Ok(if readable { vec![incident] } else { Vec::new() })
}

fn build_filters(
    params: &SearchIncidentsRequest,
    org_scope: Option<&[Uuid]>,
) -> LocalResult<SearchFilters> {
    let mut exprs: Vec<sea_orm::sea_query::SimpleExpr> = Vec::new();

    // Always exclude soft-deleted rows.
    exprs.push(incidents::Column::DeletedAt.is_null());

    if let Some(q) = params
        .query
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let pattern = format!("%{q}%");
        exprs.push(
            incidents::Column::Title
                .ilike(&pattern)
                .or(incidents::Column::Description.ilike(&pattern)),
        );
    }

    if let Some(ids) = org_scope {
        if ids.is_empty() {
            // No matching org units => guarantee zero results.
            exprs.push(Expr::val(false));
        } else {
            exprs.push(incidents::Column::OrgUnit.is_in(ids.iter().copied()));
        }
    }

    if let Some(resolved) = params.is_resolved {
        exprs.push(if resolved {
            incidents::Column::ResolvedAt.is_not_null()
        } else {
            incidents::Column::ResolvedAt.is_null()
        });
    }

    if let Some(after) = params.occurred_after {
        exprs.push(incidents::Column::OccurredAt.gte(after));
    }
    if let Some(before) = params.occurred_before {
        exprs.push(incidents::Column::OccurredAt.lte(before));
    }

    if let Some(patron_id) = params.patron {
        exprs.push(
            incidents::Column::Id.in_subquery(
                sea_orm::sea_query::Query::select()
                    .column(involved_parties::Column::IncidentId)
                    // .table_ref() keeps the entity's schema qualifier
                    // (incidents.involved_parties); a bare Entity in a
                    // raw sea_query drops it and relies on search_path.
                    .from(involved_parties::Entity.table_ref())
                    .and_where(involved_parties::Column::PatronId.eq(patron_id))
                    .to_owned(),
            ),
        );
    }

    if params.has_active_bans == Some(true) {
        exprs.push(incidents::Column::Id.in_subquery(active_patron_ban_subquery(false)));
    }
    if params.has_active_trespass == Some(true) {
        exprs.push(incidents::Column::Id.in_subquery(active_patron_ban_subquery(true)));
    }

    Ok(SearchFilters { exprs })
}

fn active_patron_ban_subquery(is_trespass: bool) -> sea_orm::sea_query::SelectStatement {
    use sea_orm::sea_query::{Cond, Expr as SqExpr};
    sea_orm::sea_query::Query::select()
        .column(patron_ban::Column::Incident)
        .from(patron_ban::Entity.table_ref())
        .and_where(patron_ban::Column::IsTrespass.eq(is_trespass))
        .cond_where(
            Cond::any()
                .add(SqExpr::col(patron_ban::Column::ArchivesAt).is_null())
                .add(SqExpr::col(patron_ban::Column::ArchivesAt).gt(SqExpr::current_date())),
        )
        .and_where(SqExpr::col(patron_ban::Column::LiftsAt).gt(SqExpr::current_date()))
        .to_owned()
}

fn apply_filters<S>(mut q: S, f: &SearchFilters) -> S
where
    S: sea_orm::QueryFilter,
{
    for e in &f.exprs {
        q = q.filter(e.clone());
    }
    q
}

async fn run_count(db: &DatabaseConnection, f: &SearchFilters) -> LocalResult<u64> {
    let q = apply_filters(incidents::Entity::find(), f);
    Ok(q.count(db).await?)
}

/// Sortable incident columns.
///
/// An enum rather than a string so an unknown value is a deserialization
/// error, not SQL. The wire names are the UI's sort keys.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum IncidentSortColumn {
    Id,
    Title,
    IncidentDate,
    CreatedDate,
}

impl IncidentSortColumn {
    fn column(self) -> incidents::Column {
        match self {
            Self::Id => incidents::Column::Id,
            Self::Title => incidents::Column::Title,
            Self::IncidentDate => incidents::Column::OccurredAt,
            Self::CreatedDate => incidents::Column::CreatedAt,
        }
    }
}

async fn run_search(
    db: &DatabaseConnection,
    f: &SearchFilters,
    params: &SearchIncidentsRequest,
    limit: u64,
    offset: u64,
) -> LocalResult<Vec<incidents::Model>> {
    let mut q = apply_filters(incidents::Entity::find(), f);

    let descending = params
        .sort_dir
        .as_deref()
        .map(|s| s.eq_ignore_ascii_case("desc"))
        .unwrap_or(false);

    let order = if descending { Order::Desc } else { Order::Asc };

    q = if let Some(sort_by) = params.sort_by {
        q.order_by(sort_by.column(), order.clone())
            .order_by(incidents::Column::Id, order)
    } else if params.sort_incident_date == Some(true) {
        q.order_by(incidents::Column::OccurredAt, order.clone())
            .order_by(incidents::Column::Id, order)
    } else {
        // Default ordering mirrors the legacy: most-recently created first.
        q.order_by_desc(incidents::Column::CreatedAt)
    };

    Ok(q.limit(limit).offset(offset).all(db).await?)
}

/// Batch-fetch creator display names from odo-auth and org-unit labels from
/// odo-org. Each lookup is best-effort — failures leave the field None on
/// affected rows rather than failing the whole request.
async fn fetch_display_names(
    state: &AppState,
    rows: &[incidents::Model],
) -> (HashMap<Uuid, String>, HashMap<Uuid, String>) {
    let creator_ids: HashSet<Uuid> = rows.iter().map(|r| r.created_by).collect();
    let org_ids: HashSet<Uuid> = rows.iter().map(|r| r.org_unit).collect();

    let mut creators = HashMap::with_capacity(creator_ids.len());
    for id in creator_ids {
        if let Some(name) = fetch_user_display_name(state, id).await {
            creators.insert(id, name);
        }
    }

    let mut orgs = HashMap::with_capacity(org_ids.len());
    for id in org_ids {
        if let Some(name) = fetch_org_label(state, id).await {
            orgs.insert(id, name);
        }
    }

    (creators, orgs)
}

/// Org-unit label only (just the `label` field from the detail document).
async fn fetch_org_label(state: &AppState, org_unit: Uuid) -> Option<String> {
    let detail = state
        .org_client
        .get_unit_detail_by_uuid(&org_unit)
        .await
        .ok()?;
    detail
        .get("org_unit")
        .and_then(|u| u.get("label"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

/// Batched involved-parties loader for the search result set. Returns a map
/// keyed by incident_id. Resolves patron and staff display names with one
/// query per distinct referenced patron / staff member.
async fn load_involved_parties_batch(
    state: &AppState,
    incident_ids: &[i32],
) -> LocalResult<HashMap<i32, Vec<InvolvedPartyResponse>>> {
    use crate::entity::patrons;

    let parties = involved_parties::Entity::find()
        .filter(involved_parties::Column::IncidentId.is_in(incident_ids.iter().copied()))
        .all(&state.db)
        .await?;

    let patron_ids: Vec<i32> = parties.iter().filter_map(|p| p.patron_id).collect();
    let patrons: HashMap<i32, patrons::Model> = if patron_ids.is_empty() {
        HashMap::new()
    } else {
        patrons::Entity::find()
            .filter(patrons::Column::Id.is_in(patron_ids))
            .filter(patrons::Column::DeletedAt.is_null())
            .all(&state.db)
            .await?
            .into_iter()
            .map(|p| (p.id, p))
            .collect()
    };

    let staff_ids: HashSet<Uuid> = parties.iter().filter_map(|p| p.staff_id).collect();
    let mut staff_names: HashMap<Uuid, String> = HashMap::with_capacity(staff_ids.len());
    for id in staff_ids {
        if let Some(name) = fetch_user_display_name(state, id).await {
            staff_names.insert(id, name);
        }
    }

    let mut map: HashMap<i32, Vec<InvolvedPartyResponse>> = HashMap::new();
    for party in parties {
        let patron = party.patron_id.and_then(|id| patrons.get(&id));
        let staff_display_name = party.staff_id.and_then(|id| staff_names.get(&id).cloned());
        map.entry(party.incident_id)
            .or_default()
            .push(InvolvedPartyResponse {
                id: party.id,
                patron_id: party.patron_id,
                staff_id: party.staff_id,
                is_unknown_patron: patron.map(|p| p.is_unknown),
                party_type: party.party_type,
                role: party.role,
                notes: party.notes,
                patron_display_name: patron.map(|p| p.display_name.clone()),
                staff_display_name,
                external_name: party.external_name,
                external_contact: party.external_contact,
            });
    }

    Ok(map)
}

// ===========================================================================
// Activity log
// ===========================================================================

/// Event types surfaced on the incident detail "activity" tab. Excludes
/// ban-side events, which have their own endpoint.
///
/// `incident.review.*` strings here match what's actually inserted by
/// review actions: `format!("incident.review.{result}")` where `{result}`
/// is the wire string of [`crate::review::ReviewResult`] (e.g.
/// "approved-with-edits" with a hyphen, not an underscore — the legacy
/// whitelist had this typo and silently dropped those rows).
const INCIDENT_ACTIVITY_EVENT_TYPES: &[&str] = &[
    "incident.created",
    "incident.updated",
    "incident.review.submitted",
    "incident.review.approved",
    "incident.review.approved-with-edits",
    "incident.review.returned",
    "incident.review.deleted",
    "incident.review.resolved",
    "incident.review.reopened",
    // Logged on the source by `insert_incident_link`.
    "incident.related_created",
    "incident.followup_created",
    "incident.moved",
    // Ban events otherwise live on the ban's own activity view, but a
    // purged ban has no surviving row — the originating incident is the
    // only place its purge audit entry can surface.
    "ban.purged",
];

#[derive(Debug, Deserialize, ToSchema)]
pub struct GetActivityRequest {
    pub incident_id: i32,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ActivityLogEntry {
    pub id: i64,
    pub event_type: String,
    pub actor_id: Uuid,
    pub actor_name: Option<String>,
    pub org_unit: Option<Uuid>,
    pub org_unit_name: Option<String>,
    pub incident_id: Option<i32>,
    pub event_data: serde_json::Value,
    pub created_at: chrono::DateTime<chrono::FixedOffset>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct GetActivityResponse {
    pub entries: Vec<ActivityLogEntry>,
}

#[utoipa::path(
    post,
    path = "/api/v1/current/incident/activity",
    request_body = GetActivityRequest,
    responses((status = 200, body = GetActivityResponse, description = "Activity log for an incident")),
    security(("bearer" = [])),
    tag = "incidents"
)]
pub async fn get_activity(
    State(state): State<Arc<AppState>>,
    Json(params): Json<GetActivityRequest>,
) -> ApiResult<Json<GetActivityResponse>> {
    // Look up the incident's org_unit to scope the permission check.
    // The legacy implementation only ran checkauth (no perm check), but
    // gating on incident.incident.read at this org unit is the natural
    // permission and matches the rest of the incident-detail endpoints.
    let incident = load_incident(&state.db, params.incident_id).await?;

    state
        .auth_client
        .permission_required_uuid("current.incident.read", Some(&incident.org_unit))
        .await?;

    let rows = activity_log::Entity::find()
        .filter(activity_log::Column::IncidentId.eq(params.incident_id))
        .filter(
            activity_log::Column::EventType.is_in(INCIDENT_ACTIVITY_EVENT_TYPES.iter().copied()),
        )
        .order_by_desc(activity_log::Column::CreatedAt)
        .order_by_desc(activity_log::Column::Id)
        .all(&state.db)
        .await?;

    // Batch-resolve actor display names (one auth call per distinct actor)
    // and org-unit labels (one org call per distinct org_unit).
    let actor_ids: HashSet<Uuid> = rows.iter().map(|r| r.actor_id).collect();
    let mut actor_names: HashMap<Uuid, String> = HashMap::with_capacity(actor_ids.len());
    for id in actor_ids {
        if let Some(name) = fetch_user_display_name(&state, id).await {
            actor_names.insert(id, name);
        }
    }

    let org_ids: HashSet<Uuid> = rows.iter().filter_map(|r| r.org_unit).collect();
    let mut org_names: HashMap<Uuid, String> = HashMap::with_capacity(org_ids.len());
    for id in org_ids {
        if let Some(name) = fetch_org_label(&state, id).await {
            org_names.insert(id, name);
        }
    }

    let entries = rows
        .into_iter()
        .map(|r| ActivityLogEntry {
            id: r.id,
            event_type: r.event_type,
            actor_id: r.actor_id,
            actor_name: actor_names.get(&r.actor_id).cloned(),
            org_unit: r.org_unit,
            org_unit_name: r.org_unit.and_then(|id| org_names.get(&id).cloned()),
            incident_id: r.incident_id,
            event_data: r.event_data,
            created_at: r.created_at,
        })
        .collect();

    Ok(Json(GetActivityResponse { entries }))
}

// ===========================================================================
// Create incident
// ===========================================================================
//
// The legacy create_incident handler is ~877 lines because it inlines every
// downstream operation: template mappings, involved parties (with unknown-
// patron creation), external links, attachments (writing to asset.file_upload),
// and `pending_bans` metadata (which creates bans/trespasses and triggers
// notifications).
//
// `pending_bans` / `pending_extends` are now handled via
// `bans::apply_pending_bans` (called pre-commit) +
// `bans::fire_pending_ban_notifications` (post-commit, best-effort).
//
// Attachments are bound via `attachment_file_upload_ids` on the request:
// the UI uploads files through odo-asset (which writes the
// `asset.file_upload` row) and passes the returned ids; we only write
// the `incidents.attachments` join row. Same contract as
// `patron.photo.create` and `ban.add-to`.

#[derive(Debug, Deserialize, Clone, ToSchema)]
pub struct CreateInvolvedParty {
    pub party_type: String,
    #[serde(default)]
    pub patron_id: Option<i32>,
    #[serde(default)]
    pub staff_id: Option<Uuid>,
    #[serde(default)]
    pub external_name: Option<String>,
    #[serde(default)]
    pub external_contact: Option<String>,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub is_unknown_patron: Option<bool>,
}

/// Shape the UI renders for an attachment (form-side AND incident-detail).
/// Pulled from `asset.file_upload` via `state.asset_client.get_files` on
/// read; never written by `current` directly (the UI uploads through
/// odo-asset before calling create / update).
#[derive(Debug, Serialize, Clone, ToSchema)]
pub struct AttachmentResponse {
    /// The file's stable odo-asset uuid (matches the ids the client sends
    /// in `attachment_file_upload_ids` / `remove_attachment_ids`).
    pub id: Uuid,
    /// Original filename the user picked, suitable for display.
    pub original_name: String,
    /// MIME type echoed back so the UI can pick the right renderer.
    /// The category is derived from this prefix (image/* → photo, etc.).
    pub mime_type: Option<String>,
    pub size: Option<i32>,
    pub relative_path: String,
    /// Echoed back to keep the UI's existing
    /// `attachments.filter(a => a.category === 'photo')` rendering paths
    /// unchanged. Derived from `mime_type`.
    pub category: String,
}

#[derive(Debug, Deserialize, Clone, ToSchema)]
pub struct CreateExternalLink {
    pub url: String,
    pub title: String,
    #[serde(default)]
    pub link_type: Option<i32>,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateIncidentRequest {
    pub org_unit: Uuid,
    pub title: String,
    pub description: String,

    #[serde(default)]
    pub sub_location: Option<i32>,
    #[serde(default)]
    pub template_ids: Option<Vec<i32>>,
    #[serde(default)]
    pub called_emergency: Option<bool>,
    #[serde(default)]
    pub occurred_at: Option<chrono::DateTime<chrono::FixedOffset>>,

    /// Free-form metadata. One nested key is extracted out and handled
    /// specially:
    ///   - `external_links`: Vec<CreateExternalLink> — written to
    ///     incidents.external_link (and removed from the metadata that's
    ///     persisted on the incident row itself).
    ///
    /// `pending_bans` / `pending_extends` are also read from metadata
    /// and handled by `bans::apply_pending_bans` — they're not stripped
    /// (so the original intent survives in the persisted blob for
    /// audit) but they do not affect the row otherwise.
    ///
    /// The UI sometimes double-stringifies this (sends `metadata: "{...}"`
    /// instead of `metadata: {...}`). We try the object form first and fall
    /// back to parsing a JSON string.
    #[serde(default, deserialize_with = "deserialize_metadata")]
    pub metadata: Option<serde_json::Value>,

    #[serde(default)]
    pub involved_parties: Vec<CreateInvolvedParty>,

    /// File-upload row ids the UI has already created via
    /// `POST /api/v1/odo/asset/upload`. Each id becomes one
    /// `incidents.attachments` join row pointing back at the file.
    /// Empty / omitted = no attachments. The legacy contract embedded
    /// full file metadata under `metadata.attachments`; that path
    /// double-wrote the file row and is gone.
    #[serde(default)]
    pub attachment_file_upload_ids: Option<Vec<Uuid>>,

    /// An existing incident this one is related to but independent of
    /// (written as a `related` incident link). The caller needs read
    /// access at the related incident's org unit.
    #[serde(default)]
    pub related_incident_id: Option<i32>,
}

/// Accept either a JSON object or a JSON-encoded string (the latter is what
/// the UI's `JSON.stringify(metadata)` produces).
fn deserialize_metadata<'de, D>(d: D) -> Result<Option<serde_json::Value>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw: Option<serde_json::Value> = Option::deserialize(d)?;
    match raw {
        Some(serde_json::Value::String(s)) => serde_json::from_str(&s)
            .map(Some)
            .map_err(serde::de::Error::custom),
        other => Ok(other),
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CreateIncidentResponse {
    pub id: i32,
    pub created_at: Option<chrono::DateTime<chrono::FixedOffset>>,
    pub updated_at: Option<chrono::DateTime<chrono::FixedOffset>>,
    pub occurred_at: chrono::DateTime<chrono::FixedOffset>,
    /// ids of bans created via `metadata.pending_bans[]`. Empty when
    /// the form didn't toggle any inline bans. Best-effort: bad
    /// entries are skipped with a warn-log, not surfaced as errors.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub created_ban_ids: Vec<i32>,
    /// ids of bans extended via `metadata.pending_extends[]`. Same
    /// best-effort semantics as `created_ban_ids`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub extended_ban_ids: Vec<i32>,
}

#[utoipa::path(
    post,
    path = "/api/v1/current/incident/create",
    request_body = CreateIncidentRequest,
    responses((status = 200, body = CreateIncidentResponse, description = "Newly created incident's identifiers")),
    security(("bearer" = [])),
    tag = "incidents"
)]
pub async fn create_incident(
    State(state): State<Arc<AppState>>,
    Json(params): Json<CreateIncidentRequest>,
) -> ApiResult<Json<CreateIncidentResponse>> {
    let user_id = RequestContext::user_uuid().ok_or(LocalError::unauthenticated())?;

    state
        .auth_client
        .permission_required_uuid("current.incident.write", Some(&params.org_unit))
        .await?;

    tracing::info!(
        org_unit = %params.org_unit,
        title = %params.title,
        "CreateIncident"
    );

    // An incident records where something happened: a library service
    // point, not a region, a locker or a partner's site.
    service_points::require_service_point_by_uuid(&state, params.org_unit).await?;

    // Validate attachment ids against odo-asset before opening the txn, so
    // the network round-trip doesn't hold the transaction open (same reason
    // the permission check above runs pre-txn).
    if let Some(ids) = params.attachment_file_upload_ids.as_ref() {
        validate_attachment_ids(&state, user_id, ids).await?;
    }
    if let Some(sl) = params.sub_location {
        ensure_sub_location_visible(&state, params.org_unit, sl).await?;
    }

    let related = match params.related_incident_id {
        Some(related_id) => {
            let related = load_incident(&state.db, related_id).await?;
            state
                .auth_client
                .permission_required_uuid("current.incident.read", Some(&related.org_unit))
                .await?;
            Some(related)
        }
        None => None,
    };

    // Pull out the special metadata fields so they don't end up persisted
    // twice (once on the incident row, once via their proper tables).
    let (clean_metadata, external_links_param) = extract_special_metadata(params.metadata.as_ref());

    let txn = state.db.begin().await?;

    let incident = insert_incident(&txn, &params, user_id, clean_metadata.as_ref()).await?;
    log_incident_created(&txn, incident.id, params.org_unit, user_id, &params.title).await?;

    if let Some(ids) = params.template_ids.as_ref() {
        insert_template_mappings(&txn, incident.id, ids).await?;
    }

    insert_involved_parties(&txn, incident.id, user_id, &params.involved_parties).await?;
    insert_external_links(&txn, incident.id, user_id, &external_links_param).await?;
    if let Some(ids) = params.attachment_file_upload_ids.as_ref() {
        insert_attachments(&txn, incident.id, ids).await?;
    }
    if let Some(related) = related.as_ref() {
        insert_incident_link(&txn, incident.id, related, LINK_TYPE_RELATED, user_id).await?;
    }

    // Inline ban creates/extends from the New Incident form. The
    // permission check we already ran (`incident.incident.write` at
    // params.org_unit) doubles as the gate for these — incident-level
    // write rights at an org imply ban writes at that same org by
    // policy. Pre-commit so an incident-create failure also rolls
    // these back.
    let pending_outcome = crate::bans::apply_pending_bans(
        &txn,
        params.metadata.as_ref(),
        incident.id,
        params.org_unit,
        user_id,
    )
    .await?;

    txn.commit().await?;

    // Notifications fire post-commit (best-effort). Each enqueue
    // failure is logged inside `fire_pending_ban_notifications` and
    // doesn't fail the incident-create.
    crate::bans::fire_pending_ban_notifications(&state, pending_outcome.notifications).await;

    Ok(Json(CreateIncidentResponse {
        id: incident.id,
        created_at: incident.created_at,
        updated_at: incident.updated_at,
        occurred_at: incident.occurred_at,
        created_ban_ids: pending_outcome.created_ban_ids,
        extended_ban_ids: pending_outcome.extended_ban_ids,
    }))
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Pull `external_links` out of metadata (it goes to its own table)
/// and return the cleaned metadata for persistence on the incident row.
/// Robustly handles missing/non-object metadata.
///
/// Attachments used to be split out here too (the legacy UI embedded
/// full file metadata under `metadata.attachments`). The UI now uploads
/// through odo-asset first and passes
/// `attachment_file_upload_ids` at the top level, so the metadata blob
/// no longer carries any attachment payload to extract.
fn extract_special_metadata(
    metadata: Option<&serde_json::Value>,
) -> (Option<serde_json::Value>, Vec<CreateExternalLink>) {
    let Some(meta) = metadata else {
        return (None, Vec::new());
    };

    let mut clean = meta.clone();
    let mut external_links_param = Vec::new();

    if let Some(obj) = clean.as_object_mut()
        && let Some(raw) = obj.remove("external_links")
    {
        match serde_json::from_value::<Vec<CreateExternalLink>>(raw) {
            Ok(parsed) => external_links_param = parsed,
            Err(e) => {
                tracing::warn!(error = %e, "metadata.external_links did not parse; ignoring")
            }
        }
    }

    (Some(clean), external_links_param)
}

async fn insert_incident<C: ConnectionTrait>(
    txn: &C,
    params: &CreateIncidentRequest,
    user_id: Uuid,
    metadata: Option<&serde_json::Value>,
) -> LocalResult<incidents::Model> {
    let mut model = incidents::ActiveModel {
        org_unit: Set(params.org_unit),
        title: Set(params.title.clone()),
        description: Set(Some(params.description.clone())),
        created_by: Set(user_id),
        ..Default::default()
    };

    if let Some(sub) = params.sub_location {
        model.sub_location = Set(Some(sub));
    }
    if let Some(emerg) = params.called_emergency {
        model.called_emergency = Set(Some(emerg));
    }
    if let Some(occurred) = params.occurred_at {
        model.occurred_at = Set(occurred);
    }
    if let Some(meta) = metadata {
        // Persist as a real JSON object in the jsonb column. The legacy
        // path wrote a string-of-JSON (`{"key":"value"}` stored as the
        // string `"{\"key\":\"value\"}"`), which the UI then had to
        // JSON.parse on the way out. That worked but compounded on
        // every save — each round-trip added another quoting layer,
        // turning `{}` into `"{}"` into `"\"{}\""` and so on.
        // `deserialize_metadata` already unwraps the UI's
        // `JSON.stringify` on input, so by this point `meta` is a real
        // object and we just store it.
        model.metadata = Set(Some(meta.clone()));
    }

    let inserted = model.insert(txn).await?;
    tracing::info!(incident_id = inserted.id, "incident created");
    Ok(inserted)
}

async fn log_incident_created<C: ConnectionTrait>(
    txn: &C,
    incident_id: i32,
    org_unit: Uuid,
    user_id: Uuid,
    title: &str,
) -> LocalResult<()> {
    let row = activity_log::ActiveModel {
        event_type: Set("incident.created".to_string()),
        actor_id: Set(user_id),
        org_unit: Set(Some(org_unit)),
        incident_id: Set(Some(incident_id)),
        event_data: Set(serde_json::json!({"title": title})),
        ..Default::default()
    };
    row.insert(txn).await?;
    Ok(())
}

async fn insert_template_mappings<C: ConnectionTrait>(
    txn: &C,
    incident_id: i32,
    template_ids: &[i32],
) -> LocalResult<()> {
    if template_ids.is_empty() {
        return Ok(());
    }
    let rows: Vec<incident_template_map::ActiveModel> = template_ids
        .iter()
        .map(|tid| incident_template_map::ActiveModel {
            incident: Set(incident_id),
            template: Set(*tid),
            ..Default::default()
        })
        .collect();
    incident_template_map::Entity::insert_many(rows)
        .exec(txn)
        .await?;
    Ok(())
}

async fn insert_involved_parties<C: ConnectionTrait>(
    txn: &C,
    incident_id: i32,
    user_id: Uuid,
    parties: &[CreateInvolvedParty],
) -> LocalResult<()> {
    for party in parties {
        let patron_id = if party.is_unknown_patron.unwrap_or(false) && party.patron_id.is_none() {
            // Create an "unknown patron" record on demand so we have something
            // to attach the involved-party row to. Mirrors the legacy shape.
            let unknown_name = format!("Unknown (Incident #{incident_id})");
            let new_patron = patrons::ActiveModel {
                first_name: Set(unknown_name.clone()),
                last_name: Set(String::new()),
                is_unknown: Set(true),
                created_by: Set(Some(user_id)),
                ..Default::default()
            };
            let created = new_patron.insert(txn).await?;
            tracing::info!(
                incident_id,
                patron_id = created.id,
                "created unknown patron for incident"
            );
            Some(created.id)
        } else {
            party.patron_id
        };

        let row = involved_parties::ActiveModel {
            incident_id: Set(incident_id),
            party_type: Set(party.party_type.clone()),
            patron_id: Set(patron_id),
            staff_id: Set(party.staff_id),
            external_name: Set(party.external_name.clone()),
            external_contact: Set(party.external_contact.clone()),
            role: Set(party.role.clone()),
            notes: Set(party.notes.clone()),
            ..Default::default()
        };
        row.insert(txn).await?;
    }
    Ok(())
}

async fn insert_external_links<C: ConnectionTrait>(
    txn: &C,
    incident_id: i32,
    user_id: Uuid,
    links: &[CreateExternalLink],
) -> LocalResult<()> {
    if links.is_empty() {
        return Ok(());
    }
    let now: chrono::DateTime<chrono::FixedOffset> = chrono::Utc::now().into();
    let rows: Vec<external_link::ActiveModel> = links
        .iter()
        .map(|l| external_link::ActiveModel {
            incident: Set(Some(incident_id)),
            url: Set(l.url.clone()),
            title: Set(l.title.clone()),
            link_type: Set(l.link_type),
            description: Set(l.description.clone()),
            added_by: Set(Some(user_id)),
            added_at: Set(now),
            // `restricted_access` defaults to false at the DB level but
            // the entity column is NOT NULL, so set it explicitly here.
            restricted_access: Set(false),
            ..Default::default()
        })
        .collect();
    external_link::Entity::insert_many(rows).exec(txn).await?;
    Ok(())
}

/// Validate that every id resolves to a live file in odo-asset that the
/// caller uploaded, before we bind it.
///
/// Two checks, both yielding a clean 400 rather than trusting the client:
///   - The id must resolve. `get_files` omits missing/soft-deleted rows, so
///     any id absent from its response is unknown or deleted. (The DB FK
///     alone would only catch a truly-nonexistent id, as a 500.)
///   - The file's `uploaded_by` must be the caller. Files are uploaded and
///     linked by the same user, so this is a valid ownership invariant — it
///     stops one user binding another user's file by guessing its
///     (sequential) id. This is the real authorization gate; it holds even
///     if an id leaks.
async fn validate_attachment_ids(state: &AppState, user_id: Uuid, ids: &[Uuid]) -> LocalResult<()> {
    if ids.is_empty() {
        return Ok(());
    }
    // Map uuid -> uploader uuid for the files that resolved.
    let owners: std::collections::HashMap<Uuid, Option<Uuid>> = state
        .asset_client
        .get_files_by_uuid(ids)
        .await?
        .into_iter()
        .map(|f| (f.uuid, f.uploaded_by_uuid))
        .collect();

    // Unknown/deleted: requested but not returned.
    let mut missing: Vec<Uuid> = ids
        .iter()
        .copied()
        .filter(|id| !owners.contains_key(id))
        .collect();
    if !missing.is_empty() {
        missing.sort_unstable();
        missing.dedup();
        return Err(LocalError::invalid_input(format!(
            "unknown or deleted file_upload id(s): {missing:?}"
        )));
    }

    // Not owned by the caller.
    let mut not_owned: Vec<Uuid> = ids
        .iter()
        .copied()
        .filter(|id| owners.get(id) != Some(&Some(user_id)))
        .collect();
    if !not_owned.is_empty() {
        not_owned.sort_unstable();
        not_owned.dedup();
        return Err(LocalError::invalid_input(format!(
            "file_upload id(s) not owned by caller: {not_owned:?}"
        )));
    }
    Ok(())
}

/// Bind already-uploaded files (rows in `asset.file_upload` that odo-asset
/// wrote during the UI's upload step) to this incident by inserting
/// `incidents.attachments` join rows. The file_upload rows themselves
/// are not touched here — that's odo-asset's job. Callers must run
/// `validate_attachment_ids` first.
async fn insert_attachments<C: ConnectionTrait>(
    txn: &C,
    incident_id: i32,
    file_upload_ids: &[Uuid],
) -> LocalResult<()> {
    if file_upload_ids.is_empty() {
        return Ok(());
    }
    let rows: Vec<attachments::ActiveModel> = file_upload_ids
        .iter()
        .map(|id| attachments::ActiveModel {
            incident_id: Set(Some(incident_id)),
            file_upload: Set(Some(*id)),
            // activity_log_id is not set on creation-time attachments;
            // only attachments added via `ban.add_to` or the "add to
            // incident" follow-up flows link to a specific activity row.
            activity_log_id: ActiveValue::NotSet,
            ..Default::default()
        })
        .collect();
    attachments::Entity::insert_many(rows).exec(txn).await?;
    Ok(())
}

/// Write the link from a newly created incident back to `source`, and log
/// it on the source so its history shows the new incident.
async fn insert_incident_link<C: ConnectionTrait>(
    txn: &C,
    incident_id: i32,
    source: &incidents::Model,
    link_type: &str,
    user_id: Uuid,
) -> LocalResult<()> {
    incident_links::ActiveModel {
        incident_id: Set(incident_id),
        linked_incident_id: Set(source.id),
        link_type: Set(link_type.to_string()),
        created_by: Set(Some(user_id)),
        ..Default::default()
    }
    .insert(txn)
    .await?;

    activity_log::ActiveModel {
        event_type: Set(format!("incident.{link_type}_created")),
        actor_id: Set(user_id),
        org_unit: Set(Some(source.org_unit)),
        incident_id: Set(Some(source.id)),
        event_data: Set(serde_json::json!({ "linked_incident_id": incident_id })),
        ..Default::default()
    }
    .insert(txn)
    .await?;
    Ok(())
}

/// Same visibility rule as sub-location/list: a sub-location defined on the
/// org unit itself or on one of its ancestors, and not deleted.
async fn ensure_sub_location_visible(
    state: &AppState,
    org_unit: Uuid,
    sub_location: i32,
) -> LocalResult<()> {
    let visible_orgs = state.org_client.ancestor_uuids(&org_unit).await?;
    let valid = sub_locations::Entity::find_by_id(sub_location)
        .filter(sub_locations::Column::OrgUnit.is_in(visible_orgs))
        .filter(sub_locations::Column::DeletedAt.is_null())
        .one(&state.db)
        .await?
        .is_some();
    if valid {
        Ok(())
    } else {
        Err(LocalError::invalid_input(format!(
            "sub-location {sub_location} does not belong to the incident's org unit"
        )))
    }
}

/// A follow-up's templates and sub-location (always empty) come from its
/// source and cannot be edited. Values equal to the current ones are
/// accepted, since the edit form sends them back on every save.
async fn ensure_followup_fields_unchanged<C: ConnectionTrait>(
    db: &C,
    existing: &incidents::Model,
    params: &UpdateIncidentRequest,
) -> LocalResult<()> {
    if params.template_ids.is_none() && params.sub_location.is_none() {
        return Ok(());
    }
    if followup_source_id(db, existing.id).await?.is_none() {
        return Ok(());
    }

    if params.sub_location.is_some() && params.sub_location != existing.sub_location {
        return Err(LocalError::invalid_input(
            "a follow-up incident's sub-location cannot be changed",
        ));
    }

    if let Some(requested) = params.template_ids.as_ref() {
        let requested: HashSet<i32> = requested.iter().copied().collect();
        let current: HashSet<i32> = incident_template_map::Entity::find()
            .filter(incident_template_map::Column::Incident.eq(existing.id))
            .all(db)
            .await?
            .into_iter()
            .map(|m| m.template)
            .collect();
        if requested != current {
            return Err(LocalError::invalid_input(
                "a follow-up incident's templates cannot be changed",
            ));
        }
    }
    Ok(())
}

// ===========================================================================
// create_followup
// ===========================================================================

/// A follow-up is a full incident (own review cycle) that continues an
/// earlier one. Everything but the narrative, occurrence time and
/// attachments is taken from the source: org unit, title, templates and
/// involved parties. Sub-location is left empty, and no bans or
/// trespasses can be attached to it, now or later.
#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateFollowupRequest {
    pub source_incident_id: i32,
    pub description: String,
    #[serde(default)]
    pub occurred_at: Option<chrono::DateTime<chrono::FixedOffset>>,
    #[serde(default)]
    pub attachment_file_upload_ids: Option<Vec<Uuid>>,
}

#[utoipa::path(
    post,
    path = "/api/v1/current/incident/followup/create",
    request_body = CreateFollowupRequest,
    responses((status = 200, body = CreateIncidentResponse, description = "Newly created follow-up incident's identifiers")),
    security(("bearer" = [])),
    tag = "incidents"
)]
pub async fn create_followup(
    State(state): State<Arc<AppState>>,
    Json(params): Json<CreateFollowupRequest>,
) -> ApiResult<Json<CreateIncidentResponse>> {
    let user_id = RequestContext::user_uuid().ok_or(LocalError::unauthenticated())?;

    if params.description.trim().is_empty() {
        return Err(LocalError::invalid_input("description is required").into());
    }

    let source = load_incident(&state.db, params.source_incident_id).await?;

    // The follow-up lands at the source's org unit, so that is where the
    // caller needs write access.
    state
        .auth_client
        .permission_required_uuid("current.incident.write", Some(&source.org_unit))
        .await?;

    tracing::info!(source_incident_id = source.id, "CreateFollowup");

    if let Some(ids) = params.attachment_file_upload_ids.as_ref() {
        validate_attachment_ids(&state, user_id, ids).await?;
    }

    let txn = state.db.begin().await?;

    let mut model = incidents::ActiveModel {
        org_unit: Set(source.org_unit),
        title: Set(source.title.clone()),
        description: Set(Some(params.description.clone())),
        created_by: Set(user_id),
        ..Default::default()
    };
    if let Some(occurred) = params.occurred_at {
        model.occurred_at = Set(occurred);
    }
    let incident = model.insert(&txn).await?;
    log_incident_created(&txn, incident.id, source.org_unit, user_id, &source.title).await?;

    let template_ids: Vec<i32> = incident_template_map::Entity::find()
        .filter(incident_template_map::Column::Incident.eq(source.id))
        .all(&txn)
        .await?
        .into_iter()
        .map(|m| m.template)
        .collect();
    insert_template_mappings(&txn, incident.id, &template_ids).await?;

    // Copy the parties as they stand on the source. These point at the
    // same patron / staff records (an unknown patron included), so the
    // follow-up shows up in each patron's history.
    let parties: Vec<involved_parties::ActiveModel> = involved_parties::Entity::find()
        .filter(involved_parties::Column::IncidentId.eq(source.id))
        .all(&txn)
        .await?
        .into_iter()
        .map(|p| involved_parties::ActiveModel {
            incident_id: Set(incident.id),
            party_type: Set(p.party_type),
            patron_id: Set(p.patron_id),
            staff_id: Set(p.staff_id),
            external_name: Set(p.external_name),
            external_contact: Set(p.external_contact),
            role: Set(p.role),
            notes: Set(p.notes),
            ..Default::default()
        })
        .collect();
    if !parties.is_empty() {
        involved_parties::Entity::insert_many(parties)
            .exec(&txn)
            .await?;
    }

    if let Some(ids) = params.attachment_file_upload_ids.as_ref() {
        insert_attachments(&txn, incident.id, ids).await?;
    }
    insert_incident_link(&txn, incident.id, &source, LINK_TYPE_FOLLOWUP, user_id).await?;

    txn.commit().await?;

    tracing::info!(
        incident_id = incident.id,
        source_incident_id = source.id,
        "follow-up created"
    );

    Ok(Json(CreateIncidentResponse {
        id: incident.id,
        created_at: incident.created_at,
        updated_at: incident.updated_at,
        occurred_at: incident.occurred_at,
        created_ban_ids: Vec::new(),
        extended_ban_ids: Vec::new(),
    }))
}

// ===========================================================================
// update_incident
// ===========================================================================

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateIncidentRequest {
    pub id: i32,

    // --- Scalar fields. Omitted fields are left untouched. ---
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// Same `JSON.stringify(...)` quirk as create: the UI sends this
    /// pre-stringified, so we use the shared deserializer that unwraps
    /// the outer string layer. Without this, the wrapping piles up on
    /// each save (`{}` → `"{}"` → `"\"{}\""`) and breaks downstream
    /// readers.
    #[serde(default, deserialize_with = "deserialize_metadata")]
    pub metadata: Option<serde_json::Value>,
    #[serde(default)]
    pub sub_location: Option<i32>,
    #[serde(default)]
    pub called_emergency: Option<bool>,
    #[serde(default)]
    pub occurred_at: Option<chrono::DateTime<chrono::FixedOffset>>,

    // NOTE: there's deliberately no `org_unit` field here. The legacy
    // endpoint accepted one and would silently move an incident to a
    // different org, which means a caller who held
    // `incident.incident.write` at the source could relocate the
    // incident to an org they had no write rights on — and any
    // subsequent reviewer/permission checks at the new org would then
    // pass or fail according to *that* org's rules. We drop the field
    // entirely; org moves go through `incident/move`, which checks both
    // ends and handles review state and linked bans.
    /// One-way latch: setting `true` resolves an unresolved incident
    /// (sets `resolved_at` + `resolved_by`). `false` does nothing — to
    /// reopen, use `incident.review.create` with `result: "reopened"`,
    /// which goes through the review-chain permission checks.
    #[serde(default)]
    pub is_resolved: Option<bool>,

    /// One-way latch: setting `true` soft-deletes the incident. `false`
    /// does nothing. Legacy did not support undelete via this endpoint
    /// either.
    #[serde(default)]
    pub is_deleted: Option<bool>,

    /// Full-replace semantics: passing `Some([..])` clears the
    /// incident's existing `incident_template_map` rows and inserts a
    /// new mapping for each id. Passing `Some([])` clears all
    /// templates. `None` (the field omitted from the payload) leaves
    /// the existing mapping untouched — "no change" rather than
    /// "clear", same shape as the legacy port (CRT-88).
    ///
    /// Refused for a follow-up unless it matches the current mapping, as
    /// is any `sub_location`: both are inherited from the source.
    #[serde(default)]
    pub template_ids: Option<Vec<i32>>,

    // --- Diff-style mutations on related rows. ---
    #[serde(default)]
    pub add_involved_parties: Option<Vec<CreateInvolvedParty>>,
    #[serde(default)]
    pub remove_involved_parties: Option<Vec<i32>>,
    #[serde(default)]
    pub add_external_links: Option<Vec<CreateExternalLink>>,
    #[serde(default)]
    pub remove_external_links: Option<Vec<i32>>,

    /// file_upload row ids to bind to this incident, same contract as
    /// create's `attachment_file_upload_ids`: odo-asset already wrote the
    /// `asset.file_upload` row at upload time; we only add the
    /// `incidents.attachments` join row.
    #[serde(default)]
    pub add_attachment_file_upload_ids: Option<Vec<Uuid>>,
    /// file_upload ids to unlink from this incident. These match the
    /// `id` field returned for each attachment by `incident/get` (which
    /// is the file_upload id, not the join-row id). We delete the
    /// `incidents.attachments` join rows pointing at these files; the
    /// `asset.file_upload` rows are left intact — deleting the file is
    /// odo-asset's `files/delete` endpoint's job.
    #[serde(default)]
    pub remove_attachment_ids: Option<Vec<Uuid>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UpdateIncidentResponse {
    pub id: i32,
    pub org_unit: Uuid,
    pub sub_location: Option<i32>,
    pub title: String,
    pub description: Option<String>,
    pub called_emergency: Option<bool>,
    pub occurred_at: chrono::DateTime<chrono::FixedOffset>,
    pub created_by: Uuid,
    pub created_at: Option<chrono::DateTime<chrono::FixedOffset>>,
    pub updated_at: Option<chrono::DateTime<chrono::FixedOffset>>,
    pub resolved_by: Option<Uuid>,
    pub resolved_at: Option<chrono::DateTime<chrono::FixedOffset>>,
    pub deleted_at: Option<chrono::DateTime<chrono::FixedOffset>>,
    pub metadata: Option<serde_json::Value>,
}

impl From<incidents::Model> for UpdateIncidentResponse {
    fn from(m: incidents::Model) -> Self {
        Self {
            id: m.id,
            org_unit: m.org_unit,
            sub_location: m.sub_location,
            title: m.title,
            description: m.description,
            called_emergency: m.called_emergency,
            occurred_at: m.occurred_at,
            created_by: m.created_by,
            created_at: m.created_at,
            updated_at: m.updated_at,
            resolved_by: m.resolved_by,
            resolved_at: m.resolved_at,
            deleted_at: m.deleted_at,
            metadata: m.metadata,
        }
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/current/incident/update",
    request_body = UpdateIncidentRequest,
    responses((status = 200, body = UpdateIncidentResponse, description = "Updated incident row")),
    security(("bearer" = [])),
    tag = "incidents"
)]
pub async fn update_incident(
    State(state): State<Arc<AppState>>,
    Json(params): Json<UpdateIncidentRequest>,
) -> ApiResult<Json<UpdateIncidentResponse>> {
    let user_id = RequestContext::user_uuid().ok_or(LocalError::unauthenticated())?;

    // Permission check runs against the incident's existing org_unit.
    // org_unit is immutable through this endpoint (see request struct
    // comment), so there's no risk of the caller editing under one
    // org's perms and the change landing under another's.
    let existing = incidents::Entity::find_by_id(params.id)
        .filter(incidents::Column::DeletedAt.is_null())
        .one(&state.db)
        .await?
        .ok_or_else(|| LocalError::not_found(format!("incident {}", params.id)))?;
    let org_unit = existing.org_unit;

    state
        .auth_client
        .permission_required_uuid("current.incident.write", Some(&org_unit))
        .await?;

    tracing::info!(incident_id = params.id, %org_unit, "UpdateIncident");

    // Validate newly-bound attachment ids against odo-asset before the txn
    // (see the matching note in create_incident). Removals aren't validated:
    // unlinking an already-gone file is a harmless no-op.
    if let Some(ids) = params.add_attachment_file_upload_ids.as_ref() {
        validate_attachment_ids(&state, user_id, ids).await?;
    }

    ensure_followup_fields_unchanged(&state.db, &existing, &params).await?;
    // Only a changed value is checked: the form echoes the current one on
    // every save, and it may since have been deleted.
    if let Some(sl) = params
        .sub_location
        .filter(|sl| Some(*sl) != existing.sub_location)
    {
        ensure_sub_location_visible(&state, org_unit, sl).await?;
    }

    let now: chrono::DateTime<chrono::FixedOffset> = chrono::Utc::now().into();
    let was_resolved = existing.resolved_at.is_some();
    let was_deleted = existing.deleted_at.is_some();

    let txn = state.db.begin().await?;

    // 1. Scalar update on the incidents row. We always bump updated_at,
    //    even when no other field changes, to match legacy.
    let mut active: incidents::ActiveModel = existing.into();
    active.updated_at = Set(Some(now));

    if let Some(v) = params.title {
        active.title = Set(v);
    }
    if let Some(v) = params.description {
        active.description = Set(Some(v));
    }
    if let Some(v) = params.metadata {
        // Write a real JSON object, not a stringified copy — see the
        // matching note in `insert_incident`. `deserialize_metadata`
        // has already unwrapped the UI's `JSON.stringify` on input.
        active.metadata = Set(Some(v));
    }
    if let Some(v) = params.sub_location {
        active.sub_location = Set(Some(v));
    }
    if let Some(v) = params.called_emergency {
        active.called_emergency = Set(Some(v));
    }
    if let Some(v) = params.occurred_at {
        active.occurred_at = Set(v);
    }

    // One-way latches: only apply when the incident is not already in
    // the target state. Setting is_resolved=false has no effect; reopen
    // goes through review.create with result="reopened" so the chain
    // permission check applies.
    if params.is_resolved.unwrap_or(false) && !was_resolved {
        active.resolved_at = Set(Some(now));
        active.resolved_by = Set(Some(user_id));
    }
    if params.is_deleted.unwrap_or(false) && !was_deleted {
        active.deleted_at = Set(Some(now));
    }

    let updated = active.update(&txn).await?;

    // 2. Diff-style mutations on related rows.
    if let Some(ids) = params.remove_involved_parties.as_ref()
        && !ids.is_empty()
    {
        involved_parties::Entity::delete_many()
            .filter(involved_parties::Column::IncidentId.eq(params.id))
            .filter(involved_parties::Column::Id.is_in(ids.iter().copied()))
            .exec(&txn)
            .await?;
    }
    if let Some(parties) = params.add_involved_parties.as_ref()
        && !parties.is_empty()
    {
        insert_involved_parties(&txn, params.id, user_id, parties).await?;
    }

    if let Some(ids) = params.remove_external_links.as_ref()
        && !ids.is_empty()
    {
        external_link::Entity::delete_many()
            .filter(external_link::Column::Incident.eq(params.id))
            .filter(external_link::Column::Id.is_in(ids.iter().copied()))
            .exec(&txn)
            .await?;
    }
    if let Some(links) = params.add_external_links.as_ref() {
        insert_external_links(&txn, params.id, user_id, links).await?;
    }

    // Attachments: same diff style. Remove unlinks the join rows pointing
    // at the given file_upload ids (scoped to this incident); add binds
    // already-uploaded files. We match on the file_upload column because
    // that's the id the client knows (incident/get returns file_upload ids
    // as the attachment id, not the join-row id).
    if let Some(ids) = params.remove_attachment_ids.as_ref()
        && !ids.is_empty()
    {
        attachments::Entity::delete_many()
            .filter(attachments::Column::IncidentId.eq(params.id))
            .filter(attachments::Column::FileUpload.is_in(ids.iter().copied()))
            .exec(&txn)
            .await?;
    }
    if let Some(ids) = params.add_attachment_file_upload_ids.as_ref() {
        insert_attachments(&txn, params.id, ids).await?;
    }

    // Template mapping: full replace when present. Clearing then
    // inserting (rather than computing a diff) keeps the contract
    // simple and matches the legacy port (CRT-88). Skipping the block
    // when `template_ids` is None preserves the existing mapping —
    // "no change" semantics, not "clear".
    if let Some(ids) = params.template_ids.as_ref() {
        incident_template_map::Entity::delete_many()
            .filter(incident_template_map::Column::Incident.eq(params.id))
            .exec(&txn)
            .await?;
        if !ids.is_empty() {
            insert_template_mappings(&txn, params.id, ids).await?;
        }
        tracing::info!(
            incident_id = params.id,
            count = ids.len(),
            "Replaced incident template mappings"
        );
    }

    // 3. Activity log. event_data is empty for now — the legacy left a
    //    TODO to ship a structured changes map; we carry that forward
    //    unchanged so downstream consumers (notifications, UI activity
    //    feed) don't see a wire change.
    let log_row = activity_log::ActiveModel {
        event_type: Set("incident.updated".to_string()),
        actor_id: Set(user_id),
        org_unit: Set(Some(org_unit)),
        incident_id: Set(Some(params.id)),
        event_data: Set(serde_json::json!({})),
        ..Default::default()
    };
    log_row.insert(&txn).await?;

    txn.commit().await?;

    Ok(Json(updated.into()))
}

// ===========================================================================
// move_incident
// ===========================================================================

/// Moves an incident to another org unit. Kept out of `incident/update`
/// on purpose: a move needs write rights at both ends, interacts with the
/// review chain (chains are per location), and carries the incident's
/// bans and trespasses along with it.
#[derive(Debug, Deserialize, ToSchema)]
pub struct MoveIncidentRequest {
    pub id: i32,
    /// Destination org unit.
    pub org_unit: Uuid,
    /// Sub-location at the destination; must belong to `org_unit` or one
    /// of its ancestors. Omitted clears it, since sub-locations are per
    /// org unit.
    #[serde(default)]
    pub sub_location: Option<i32>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MovedBanResponse {
    pub id: i32,
    pub patron: i32,
    pub is_trespass: bool,
    /// Past its archive date. Archived bans move too, so the record stays
    /// consistent, but nobody is notified and no new letter is suggested.
    pub is_archived: bool,
}

/// What a move did to the incident's place in review.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum MoveReviewOutcome {
    /// Not in review (a draft, returned, or resolved): left as it was.
    Unchanged,
    /// Was in review; resubmitted at level 1 of the new location's chain.
    Resubmitted,
    /// Was in review; returned to the reporter, who must resubmit it at
    /// the new location. Happens when the new location has no review
    /// chain, or when the incident.move.review_mode setting says so.
    ReturnedToDraft,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MoveIncidentResponse {
    pub incident: UpdateIncidentResponse,
    pub previous_org_unit: Uuid,
    pub review_outcome: MoveReviewOutcome,
    /// Bans and trespasses created on this incident, now at the new org
    /// unit. Their existing letters are untouched and still name the old
    /// location.
    pub moved_bans: Vec<MovedBanResponse>,
}

/// Where an incident stands in review, as far as a move is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MoveReviewState {
    /// Never submitted, or returned to the reporter: nothing to undo.
    Draft,
    /// Waiting somewhere in the old location's chain.
    InReview,
    Resolved,
}

fn move_review_state(
    incident: &incidents::Model,
    latest: Option<review::ReviewResult>,
    latest_level: Option<i32>,
) -> MoveReviewState {
    if incident.resolved_at.is_some() {
        return MoveReviewState::Resolved;
    }
    match latest {
        None | Some(review::ReviewResult::Returned) => MoveReviewState::Draft,
        Some(_) if latest_level.unwrap_or(0) == 0 => MoveReviewState::Draft,
        Some(_) => MoveReviewState::InReview,
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/current/incident/move",
    request_body = MoveIncidentRequest,
    responses((
        status = 200,
        body = MoveIncidentResponse,
        description = "Moved incident, whether it was returned to draft, and the bans moved with it"
    )),
    security(("bearer" = [])),
    tag = "incidents"
)]
pub async fn move_incident(
    State(state): State<Arc<AppState>>,
    Json(params): Json<MoveIncidentRequest>,
) -> ApiResult<Json<MoveIncidentResponse>> {
    let user_id = RequestContext::user_uuid().ok_or(LocalError::unauthenticated())?;

    let existing = load_incident(&state.db, params.id).await?;
    let from_org = existing.org_unit;
    let to_org = params.org_unit;

    if from_org == to_org {
        return Err(LocalError::invalid_input("incident is already at that location").into());
    }

    // Write rights at both ends: otherwise a source-only writer could push
    // an incident into an org they have no rights at.
    for org in [&from_org, &to_org] {
        state
            .auth_client
            .permission_required_uuid("current.incident.write", Some(org))
            .await?;
    }

    // Unlike the usual best-effort label lookups, the destination must
    // resolve: an unknown uuid (or odo-org being down) fails the move. It
    // must also be a library service point, as on create.
    let to_detail = state.org_client.get_unit_detail_by_uuid(&to_org).await?;
    let to_unit = &to_detail["org_unit"];
    service_points::require_service_point(to_unit)?;
    let to_label = to_unit["label"]
        .as_str()
        .map(str::to_string)
        .unwrap_or_else(|| to_org.to_string());
    let from_label = fetch_org_label(&state, from_org)
        .await
        .unwrap_or_else(|| from_org.to_string());

    if let Some(sl) = params.sub_location {
        if followup_source_id(&state.db, params.id).await?.is_some() {
            return Err(
                LocalError::invalid_input("a follow-up incident has no sub-location").into(),
            );
        }
        ensure_sub_location_visible(&state, to_org, sl).await?;
    }

    let (latest_level, latest_result) = review::current_review_level(&state.db, params.id).await?;
    let review_state = move_review_state(&existing, latest_result, latest_level);

    // A resolved incident was closed under the old location's chain. Moving
    // it keeps it closed, so require closing authority at the destination.
    if review_state == MoveReviewState::Resolved
        && !review::is_user_final_reviewer(&state, to_org, user_id).await?
    {
        return Err(LocalError::permission_denied("current.review", None).into());
    }

    // The old chain's level number means nothing in the new chain (it may
    // have fewer levels, or none), so an in-review incident starts the new
    // chain over: at level 1, as though the mover had submitted it there,
    // or back in draft when there is no level 1 or the site prefers that.
    let review_outcome = if review_state != MoveReviewState::InReview {
        MoveReviewOutcome::Unchanged
    } else if settings::move_review_mode(&state.db).await? == MoveReviewMode::FirstLevel
        && review::chain_has_level(&state.db, to_org, 1).await?
    {
        MoveReviewOutcome::Resubmitted
    } else {
        MoveReviewOutcome::ReturnedToDraft
    };

    // Only bans created on this incident move. A ban that this incident
    // merely extended belongs to another incident and stays put.
    let bans = patron_ban::Entity::find()
        .filter(patron_ban::Column::Incident.eq(params.id))
        .all(&state.db)
        .await?;
    if !bans.is_empty() {
        for org in [&from_org, &to_org] {
            state
                .auth_client
                .permission_required_uuid("current.ban.write", Some(org))
                .await?;
        }
    }

    tracing::info!(
        incident_id = params.id,
        %from_org,
        %to_org,
        ?review_state,
        ?review_outcome,
        bans = bans.len(),
        "MoveIncident"
    );

    let now: chrono::DateTime<chrono::FixedOffset> = chrono::Utc::now().into();
    let previous_sub_location = existing.sub_location;
    let txn = state.db.begin().await?;

    let mut active: incidents::ActiveModel = existing.into();
    active.org_unit = Set(to_org);
    active.sub_location = Set(params.sub_location);
    active.updated_at = Set(Some(now));
    let updated = active.update(&txn).await?;

    let review_change = match review_outcome {
        MoveReviewOutcome::Unchanged => None,
        MoveReviewOutcome::Resubmitted => Some((
            review::ReviewResult::Submitted,
            1,
            format!("Moved from {from_label} to {to_label}; resubmitted for review at {to_label}."),
        )),
        MoveReviewOutcome::ReturnedToDraft => Some((
            review::ReviewResult::Returned,
            0,
            format!("Moved from {from_label} to {to_label}; resubmit for review at {to_label}."),
        )),
    };
    let new_review = if let Some((result, level, comment)) = review_change {
        let row = incident_review::ActiveModel {
            incident: Set(params.id),
            reviewed_by: Set(user_id),
            result: Set(result.as_str().to_string()),
            min_review_level: Set(level),
            comments: Set(Some(comment.clone())),
            ..Default::default()
        }
        .insert(&txn)
        .await?;
        activity_log::ActiveModel {
            event_type: Set(format!("incident.review.{}", result.as_str())),
            actor_id: Set(user_id),
            org_unit: Set(Some(to_org)),
            incident_id: Set(Some(params.id)),
            event_data: Set(serde_json::json!({ "comments": comment })),
            ..Default::default()
        }
        .insert(&txn)
        .await?;
        Some((row.id, result, level))
    } else {
        None
    };

    activity_log::ActiveModel {
        event_type: Set("incident.moved".to_string()),
        actor_id: Set(user_id),
        org_unit: Set(Some(to_org)),
        incident_id: Set(Some(params.id)),
        event_data: Set(serde_json::json!({
            "from_location": from_label,
            "to_location": to_label,
            "from_org_unit": from_org,
            "to_org_unit": to_org,
            "from_sub_location": previous_sub_location,
            "to_sub_location": params.sub_location,
            "review_outcome": review_outcome,
        })),
        ..Default::default()
    }
    .insert(&txn)
    .await?;

    let mut moved = Vec::with_capacity(bans.len());
    for ban in bans {
        let ban_from = ban.org_unit;
        let mut active: patron_ban::ActiveModel = ban.into();
        active.org_unit = Set(to_org);
        active.updated_by = Set(user_id);
        active.updated_at = Set(now);
        let ban = active.update(&txn).await?;
        let log_id = activity_log::ActiveModel {
            event_type: Set("ban.moved".to_string()),
            actor_id: Set(user_id),
            org_unit: Set(Some(to_org)),
            incident_id: Set(Some(params.id)),
            ban_id: Set(Some(ban.id)),
            event_data: Set(serde_json::json!({
                "from_location": from_label,
                "to_location": to_label,
                "from_org_unit": ban_from,
                "to_org_unit": to_org,
            })),
            ..Default::default()
        }
        .insert(&txn)
        .await?
        .id;
        moved.push((ban, log_id));
    }

    txn.commit().await?;

    // Post-commit, best-effort fan-out, same as review and ban notices.
    if let Some((review_id, result, level)) = new_review
        && let Err(e) =
            review::send_review_notifications(&state, &updated, level, user_id, review_id, &result)
                .await
    {
        tracing::error!(incident_id = params.id, error = %e, "move: review notification failed");
    }

    let moved_bans: Vec<MovedBanResponse> = moved
        .iter()
        .map(|(ban, _)| MovedBanResponse {
            id: ban.id,
            patron: ban.patron,
            is_trespass: ban.is_trespass,
            is_archived: ban.archives_at.is_some_and(|a| a <= now),
        })
        .collect();

    let actor_name = fetch_user_display_name(&state, user_id).await;
    for ((ban, log_id), summary) in moved.iter().zip(&moved_bans) {
        if summary.is_archived {
            continue;
        }
        let notice = crate::bans::BanMovedNotice {
            ban,
            activity_log_id: *log_id,
            from_org,
            to_org,
            from_label: &from_label,
            to_label: &to_label,
            moved_by: actor_name.as_deref(),
        };
        if let Err(e) = crate::bans::send_ban_moved_notification(&state, notice).await {
            tracing::error!(ban_id = ban.id, error = %e, "move: ban notification failed");
        }
    }

    Ok(Json(MoveIncidentResponse {
        incident: updated.into(),
        previous_org_unit: from_org,
        review_outcome,
        moved_bans,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_incident_id_accepts_hash_ids() {
        assert_eq!(query_incident_id("#123"), Some(123));
    }

    #[test]
    fn query_incident_id_rejects_non_ids() {
        assert_eq!(query_incident_id("123"), None);
        assert_eq!(query_incident_id("#"), None);
        assert_eq!(query_incident_id("12a"), None);
        assert_eq!(query_incident_id("-5"), None);
        assert_eq!(query_incident_id("+5"), None);
        assert_eq!(query_incident_id("# 12"), None);
        // Out of i32 range: no id, so a text search instead.
        assert_eq!(query_incident_id("#99999999999"), None);
    }

    fn incident(resolved: bool) -> incidents::Model {
        let now: chrono::DateTime<chrono::FixedOffset> = chrono::Utc::now().into();
        incidents::Model {
            id: 1,
            sub_location: None,
            title: "t".into(),
            description: None,
            metadata: None,
            custom_fields: None,
            ai_analysis: None,
            emergency_capture: None,
            created_at: Some(now),
            updated_at: Some(now),
            resolved_at: resolved.then_some(now),
            deleted_at: None,
            called_emergency: None,
            occurred_at: now,
            org_unit: Uuid::nil(),
            created_by: Uuid::nil(),
            resolved_by: None,
        }
    }

    #[test]
    fn move_review_state_classifies_review_progress() {
        use review::ReviewResult::*;
        let open = incident(false);
        assert_eq!(move_review_state(&open, None, None), MoveReviewState::Draft);
        assert_eq!(
            move_review_state(&open, Some(Returned), Some(0)),
            MoveReviewState::Draft
        );
        for r in [Submitted, Approved, ApprovedWithEdits, Reopened] {
            assert_eq!(
                move_review_state(&open, Some(r), Some(1)),
                MoveReviewState::InReview
            );
        }
        assert_eq!(
            move_review_state(&open, Some(Approved), Some(3)),
            MoveReviewState::InReview
        );
        // A resolved incident is resolved whatever its last review row says
        // (auto-resolution can leave "submitted" as the latest result).
        let closed = incident(true);
        assert_eq!(
            move_review_state(&closed, Some(Submitted), Some(2)),
            MoveReviewState::Resolved
        );
    }

    #[test]
    fn incident_sort_column_maps_to_orm_columns() {
        assert!(matches!(
            IncidentSortColumn::Id.column(),
            incidents::Column::Id
        ));
        assert!(matches!(
            IncidentSortColumn::Title.column(),
            incidents::Column::Title
        ));
        assert!(matches!(
            IncidentSortColumn::IncidentDate.column(),
            incidents::Column::OccurredAt
        ));
        assert!(matches!(
            IncidentSortColumn::CreatedDate.column(),
            incidents::Column::CreatedAt
        ));
    }

    #[test]
    fn sort_by_deserializes_whitelisted_and_rejects_unknown() {
        let req: SearchIncidentsRequest =
            serde_json::from_value(serde_json::json!({"sort_by": "incident_date"})).unwrap();
        assert!(matches!(req.sort_by, Some(IncidentSortColumn::IncidentDate)));
        assert!(serde_json::from_value::<SearchIncidentsRequest>(
            serde_json::json!({"sort_by": "password"})
        )
        .is_err());
        assert!(serde_json::from_value::<SearchIncidentsRequest>(
            serde_json::json!({"sort_by": "ii.id; drop table"})
        )
        .is_err());
    }
}

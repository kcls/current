-- Deploy current-odo:001_current_registration to pg
-- requires: odo:002_odo_seed
-- requires: odo:003_directory_upload_mapping
--
-- Everything Current installs in odo's database: its permissions, the
-- incident-* roles and their grants, its notification templates and its
-- asset directories, with their upload routing. Until this change it
-- was the registration manifest (src/odo-registration/manifest.json)
-- that odo-register applied through odo's APIs.
--
-- Each row is inserted only when its natural key is missing, so on a
-- database where odo-register installed them this changes nothing, not
-- even a row someone has edited since in odo-admin. Later changes are
-- where rows get updated.
--
-- Rows belong to the odo-registration account (002_odo_seed pins its
-- uuid), as they did under odo-register: templates name it as their
-- creator, and app.actor_id makes it the author of their version rows.
-- Templates sit at the root org unit, as the API put them; the column's
-- own default is a hard-coded id.

BEGIN;

DO $$
BEGIN
    PERFORM set_config('app.actor_id', id::text, true)
       FROM auth.usr
      WHERE uuid = '5eed0000-0000-4000-a000-000000000002';
END
$$;

INSERT INTO authz.permission (code, description) VALUES
    ('current.ban.archive',              'Archive bans'),
    ('current.ban.purge',                'Hard-delete (purge) a ban and its letters/activity history'),
    ('current.ban.read',                 'View and list bans and trespasses'),
    ('current.ban.write',                'Create, update, and delete bans and trespasses'),
    ('current.incident.read',            'View, search, and see statistics for incidents'),
    ('current.incident.write',           'Create and update incidents'),
    ('current.incident_template.read',   'View incident templates in the admin UI, including deleted ones'),
    ('current.incident_template.write',  'Create, update, and delete incident templates'),
    ('current.patron.read',              'View and search patrons'),
    ('current.patron.write',             'Create, update, and manage patron records and photos'),
    ('current.review.chain.read',        'View review chains and check if org unit has chain'),
    ('current.review.chain.write',       'Create and update review chains'),
    ('current.review.group.read',        'View and list review groups'),
    ('current.review.group.write',       'Create, update, delete review groups and manage members'),
    ('current.review.read',              'View and list incident reviews, including pending reviews'),
    ('current.review.write',             'Create incident reviews'),
    ('current.shift_note.manage_any',    'Edit or soft-delete another user''s shift note'),
    ('current.shift_note.read',          'View shift notes at or below an org unit'),
    ('current.shift_note.read_archived', 'View shift notes older than the retention window'),
    ('current.shift_note.write',         'Create shift notes; edit and soft-delete your own'),
    ('current.trespass.archive',         'Archive trespasses'),
    ('current.trespass.purge',           'Hard-delete (purge) a trespass and its letters/activity history'),
    ('odo.asset.current.patron.read',    'Read files under the current patron asset directory'),
    ('odo.asset.current.patron.write',   'Upload and delete files under the current patron asset directory'),
    ('odo.asset.current.read',           'Read files under the current asset directory'),
    ('odo.asset.current.write',          'Upload and delete files under the current asset directory')
ON CONFLICT (code) DO NOTHING;

INSERT INTO authz.role (code, label, description) VALUES
    ('incident-admin',       'Incident Admin',        'Incident Tracker System Administrator'),
    ('incident-coordinator', 'Incident Coordinator',  'Incident Tracker Community Conduct Coordinator'),
    ('incident-manager',     'Incident Manager',      'Can manage incidents and related data'),
    ('incident-staff',       'Incident Staff',        'Can perform staff duties for incidents'),
    ('incident-data',        'Incident Data Analyst', 'Incident Tracker Data Analyst')
ON CONFLICT (code) DO NOTHING;

INSERT INTO authz.role_permission (role, perm, min_depth) VALUES
    ('incident-admin',       'current.ban.archive',              0),
    ('incident-admin',       'current.ban.purge',                0),
    ('incident-admin',       'current.ban.read',                 0),
    ('incident-admin',       'current.ban.write',                0),
    ('incident-admin',       'current.incident.read',            0),
    ('incident-admin',       'current.incident.write',           0),
    ('incident-admin',       'current.incident_template.read',   0),
    ('incident-admin',       'current.incident_template.write',  0),
    ('incident-admin',       'current.patron.read',              0),
    ('incident-admin',       'current.patron.write',             0),
    ('incident-admin',       'current.review.chain.read',        0),
    ('incident-admin',       'current.review.chain.write',       0),
    ('incident-admin',       'current.review.group.read',        0),
    ('incident-admin',       'current.review.group.write',       0),
    ('incident-admin',       'current.review.read',              0),
    ('incident-admin',       'current.review.write',             0),
    ('incident-admin',       'current.trespass.archive',         0),
    ('incident-admin',       'current.trespass.purge',           0),
    ('incident-admin',       'odo.asset.current.patron.read',    0),
    ('incident-admin',       'odo.asset.current.patron.write',   0),
    ('incident-admin',       'odo.asset.current.read',           0),
    ('incident-admin',       'odo.asset.current.write',          0),
    ('incident-admin',       'odo.auth.session',                 0),
    ('incident-admin',       'odo.auth.user.read',               0),
    ('incident-admin',       'odo.notify.send',                  0),
    ('incident-coordinator', 'current.ban.archive',              0),
    ('incident-coordinator', 'current.ban.purge',                0),
    ('incident-coordinator', 'current.ban.read',                 0),
    ('incident-coordinator', 'current.ban.write',                0),
    ('incident-coordinator', 'current.incident.read',            0),
    ('incident-coordinator', 'current.incident.write',           0),
    ('incident-coordinator', 'current.incident_template.read',   0),
    ('incident-coordinator', 'current.incident_template.write',  0),
    ('incident-coordinator', 'current.patron.read',              0),
    ('incident-coordinator', 'current.patron.write',             0),
    ('incident-coordinator', 'current.review.chain.read',        0),
    ('incident-coordinator', 'current.review.read',              0),
    ('incident-coordinator', 'current.review.write',             0),
    ('incident-coordinator', 'current.shift_note.manage_any',    0),
    ('incident-coordinator', 'current.shift_note.read_archived', 0),
    ('incident-coordinator', 'current.trespass.archive',         0),
    ('incident-coordinator', 'current.trespass.purge',           0),
    ('incident-coordinator', 'odo.asset.current.patron.read',    0),
    ('incident-coordinator', 'odo.asset.current.patron.write',   0),
    ('incident-coordinator', 'odo.asset.current.read',           0),
    ('incident-coordinator', 'odo.asset.current.write',          0),
    ('incident-coordinator', 'odo.auth.session',                 0),
    ('incident-coordinator', 'odo.auth.user.read',               0),
    ('incident-coordinator', 'odo.notify.send',                  0),
    ('incident-data',        'current.ban.read',                 0),
    ('incident-data',        'current.incident.read',            0),
    ('incident-data',        'current.incident_template.read',   0),
    ('incident-data',        'current.patron.read',              0),
    ('incident-data',        'current.review.chain.read',        0),
    ('incident-data',        'current.review.group.read',        0),
    ('incident-data',        'current.review.read',              0),
    ('incident-data',        'current.shift_note.read',          0),
    ('incident-data',        'current.shift_note.read_archived', 0),
    ('incident-data',        'odo.asset.current.patron.read',    0),
    ('incident-data',        'odo.asset.current.read',           0),
    ('incident-data',        'odo.auth.session',                 0),
    ('incident-data',        'odo.auth.user.read',               0),
    ('incident-data',        'odo.notify.send',                  0),
    ('incident-manager',     'current.ban.read',                 0),
    ('incident-manager',     'current.ban.write',                0),
    ('incident-manager',     'current.incident.read',            0),
    ('incident-manager',     'current.incident.write',           0),
    ('incident-manager',     'current.patron.read',              0),
    ('incident-manager',     'current.patron.write',             0),
    ('incident-manager',     'current.review.chain.read',        0),
    ('incident-manager',     'current.review.chain.write',       0),
    ('incident-manager',     'current.review.group.read',        0),
    ('incident-manager',     'current.review.group.write',       0),
    ('incident-manager',     'current.review.read',              0),
    ('incident-manager',     'current.review.write',             0),
    ('incident-manager',     'current.shift_note.read_archived', 0),
    ('incident-manager',     'odo.asset.current.patron.read',    0),
    ('incident-manager',     'odo.asset.current.patron.write',   0),
    ('incident-manager',     'odo.asset.current.read',           0),
    ('incident-manager',     'odo.asset.current.write',          0),
    ('incident-manager',     'odo.auth.session',                 0),
    ('incident-manager',     'odo.auth.user.read',               0),
    ('incident-manager',     'odo.notify.send',                  0),
    ('incident-staff',       'current.ban.read',                 0),
    ('incident-staff',       'current.ban.write',                0),
    ('incident-staff',       'current.incident.read',            0),
    ('incident-staff',       'current.incident.write',           0),
    ('incident-staff',       'current.patron.read',              0),
    ('incident-staff',       'current.patron.write',             0),
    ('incident-staff',       'current.review.chain.read',        0),
    ('incident-staff',       'current.review.read',              0),
    ('incident-staff',       'current.review.write',             0),
    ('incident-staff',       'current.shift_note.read',          0),
    ('incident-staff',       'current.shift_note.write',         0),
    ('incident-staff',       'odo.asset.current.patron.read',    0),
    ('incident-staff',       'odo.asset.current.patron.write',   0),
    ('incident-staff',       'odo.asset.current.read',           0),
    ('incident-staff',       'odo.asset.current.write',          0),
    ('incident-staff',       'odo.auth.session',                 0),
    ('incident-staff',       'odo.auth.user.read',               0),
    ('incident-staff',       'odo.notify.send',                  0)
ON CONFLICT (role, perm) DO NOTHING;

-- On path alone: a routing (entity_type, category) another directory
-- already holds fails the deploy rather than being skipped.
INSERT INTO asset.directory (path, read_perm, write_perm, entity_type, category, description) VALUES
    ('current',               'odo.asset.current.read',        'odo.asset.current.write',        NULL,       NULL,    'Active service assets (incident photos, videos, documents)'),
    ('current/patron',        'odo.asset.current.patron.read', 'odo.asset.current.patron.write', NULL,       NULL,    'Active patron photos'),
    ('current/photos',        'odo.asset.current.read',        'odo.asset.current.write',        'incident', 'photo', 'Incident photo uploads'),
    ('current/videos',        'odo.asset.current.read',        'odo.asset.current.write',        'incident', 'video', 'Incident video uploads'),
    ('current/documents',     'odo.asset.current.read',        'odo.asset.current.write',        'incident', NULL,    'Incident uploads (catch-all category)'),
    ('current/patron/photos', 'odo.asset.current.patron.read', 'odo.asset.current.patron.write', 'patron',   NULL,    'Patron photo uploads')
ON CONFLICT (path) DO NOTHING;

-- A template code stays taken after the template is deleted, so a
-- deleted one stays deleted.
INSERT INTO notification.template (
    code, name, description, org_unit, subject_template, body_template,
    body_template_html, sample_data, is_active, created_by)
SELECT t.code, t.name, t.description,
       (SELECT id FROM org.unit WHERE parent IS NULL AND deleted_at IS NULL),
       t.subject_template, t.body_template, t.body_template_html,
       t.sample_data, t.is_active,
       (SELECT id FROM auth.usr
         WHERE uuid = '5eed0000-0000-4000-a000-000000000002')
  FROM jsonb_to_recordset($templates$[
  {
    "code": "incident-draft-reminder",
    "name": "Incident Draft Reminder",
    "description": "Reminder to the author that an incident report is still a draft and has not been submitted for review",
    "subject_template": "Reminder: Incident #{{incident_id}} hasn't been submitted for review yet",
    "body_template": "You saved incident report #{{incident_id}} at {{incident_location}} but haven't submitted it for review yet. Please submit it to start the review.",
    "body_template_html": "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n  <meta charset=\"UTF-8\">\n  <meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">\n  <meta name=\"color-scheme\" content=\"light dark\">\n  <title>Report not yet submitted</title>\n  <!--[if mso]>\n  <noscript>\n    <xml>\n      <o:OfficeDocumentSettings>\n        <o:PixelsPerInch>96</o:PixelsPerInch>\n      </o:OfficeDocumentSettings>\n    </xml>\n  </noscript>\n  <![endif]-->\n</head>\n<body style=\"margin:0; padding:0; background-color:#f5f5f5; font-family:-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif;\">\n  <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" style=\"background-color:#f5f5f5;\">\n    <tr>\n      <td align=\"center\" style=\"padding:24px 16px;\">\n        <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" style=\"max-width:520px; background-color:#ffffff; border-radius:8px; box-shadow:0 1px 3px rgba(0,0,0,0.08);\">\n          <!-- Header -->\n          <tr>\n            <td style=\"padding:24px 32px 16px 32px; border-bottom:1px solid #e5e7eb;\">\n              <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\">\n                <tr>\n                  <td>\n                    <span style=\"font-size:20px; font-weight:600; color:#1e3a5f; letter-spacing:-0.3px;\">Current</span>\n                    <span style=\"font-size:12px; color:#6b7280; margin-left:8px;\">by Odo Library System</span>\n                  </td>\n                </tr>\n              </table>\n            </td>\n          </tr>\n          <!-- Content -->\n          <tr>\n            <td style=\"padding:24px 32px;\">\n              <h1 style=\"margin:0 0 20px 0; font-size:18px; font-weight:600; color:#111827; line-height:1.4;\">\n                Your incident report hasn't been submitted for review\n              </h1>\n              <p style=\"margin:0 0 20px 0; font-size:14px; color:#4b5563; line-height:1.5;\">\n                You saved incident <strong style=\"color:#111827;\">#{{incident_id}}</strong> but haven't submitted it for review yet &mdash; it has been on record for <strong style=\"color:#111827;\">{{days_pending}}</strong> days. Submitting it routes the report through your location's review chain and notifies reviewers.\n              </p>\n              <!-- Info Card -->\n              <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" style=\"background-color:#f9fafb; border-radius:6px; margin-bottom:24px;\">\n                <tr>\n                  <td style=\"padding:16px;\">\n                    <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\">\n                      <tr>\n                        <td style=\"padding:6px 0; font-size:13px;\">\n                          <span style=\"color:#6b7280;\">Type</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-size:13px; color:#111827; text-align:right;\">\n                          {{incident_type}}\n                        </td>\n                      </tr>\n                      <tr>\n                        <td style=\"padding:6px 0; font-size:13px; border-top:1px solid #e5e7eb;\">\n                          <span style=\"color:#6b7280;\">Location</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-size:13px; color:#111827; text-align:right; border-top:1px solid #e5e7eb;\">\n                          {{incident_location}}\n                        </td>\n                      </tr>\n                      <tr>\n                        <td style=\"padding:6px 0; font-size:13px; border-top:1px solid #e5e7eb;\">\n                          <span style=\"color:#6b7280;\">Created</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-size:13px; color:#111827; text-align:right; border-top:1px solid #e5e7eb;\">\n                          {{date incident_created_at \"%b %d, %Y\" incident_timezone}}\n                        </td>\n                      </tr>\n                    </table>\n                  </td>\n                </tr>\n              </table>\n              <!-- CTA Button -->\n              <table role=\"presentation\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" align=\"center\">\n                <tr>\n                  <td style=\"border-radius:6px; background-color:#1e3a5f;\">\n                    <a href=\"{{incident_url}}\" target=\"_blank\" style=\"display:inline-block; padding:12px 24px; font-size:14px; font-weight:500; color:#ffffff; text-decoration:none;\">\n                      Submit for Review\n                    </a>\n                  </td>\n                </tr>\n              </table>\n            </td>\n          </tr>\n          <!-- Footer -->\n          <tr>\n            <td style=\"padding:16px 32px 24px 32px; border-top:1px solid #e5e7eb;\">\n              <p style=\"margin:0; font-size:12px; color:#9ca3af; line-height:1.5;\">\n                This is an automated message from Current. Please do not reply.\n              </p>\n              <p style=\"margin:8px 0 0 0; font-size:11px; color:#9ca3af;\">\n                Odo Library System\n              </p>\n            </td>\n          </tr>\n        </table>\n      </td>\n    </tr>\n  </table>\n</body>\n</html>",
    "sample_data": {
      "incident_id": "12345",
      "days_pending": "3",
      "incident_url": "https://example.com/incidents/12345",
      "incident_type": "Disruptive Behavior",
      "incident_location": "Main Street Branch",
      "incident_timezone": "America/Los_Angeles",
      "incident_created_at": "2026-01-20T09:15:00+00:00"
    },
    "is_active": true
  },
  {
    "code": "incident-review-pending",
    "name": "Incident Review Pending",
    "description": "Notification when an incident needs review (submitted or forwarded)",
    "subject_template": "Incident #{{incident_id}} needs your review",
    "body_template": "Submitted by {{source_user_name}} at {{incident_location}}. Type: {{incident_type}}",
    "body_template_html": "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n  <meta charset=\"UTF-8\">\n  <meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">\n  <meta name=\"color-scheme\" content=\"light dark\">\n  <title>Incident #{{incident_id}} needs your review</title>\n  <!--[if mso]>\n  <noscript>\n    <xml>\n      <o:OfficeDocumentSettings>\n        <o:PixelsPerInch>96</o:PixelsPerInch>\n      </o:OfficeDocumentSettings>\n    </xml>\n  </noscript>\n  <![endif]-->\n</head>\n<body style=\"margin:0; padding:0; background-color:#f5f5f5; font-family:-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif;\">\n  <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" style=\"background-color:#f5f5f5;\">\n    <tr>\n      <td align=\"center\" style=\"padding:24px 16px;\">\n        <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" style=\"max-width:520px; background-color:#ffffff; border-radius:8px; box-shadow:0 1px 3px rgba(0,0,0,0.08);\">\n          <!-- Header -->\n          <tr>\n            <td style=\"padding:24px 32px 16px 32px; border-bottom:1px solid #e5e7eb;\">\n              <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\">\n                <tr>\n                  <td>\n                    <span style=\"font-size:20px; font-weight:600; color:#1e3a5f; letter-spacing:-0.3px;\">Current</span>\n                    <span style=\"font-size:12px; color:#6b7280; margin-left:8px;\">by Odo Library System</span>\n                  </td>\n                </tr>\n              </table>\n            </td>\n          </tr>\n          <!-- Content -->\n          <tr>\n            <td style=\"padding:24px 32px;\">\n              <h1 style=\"margin:0 0 20px 0; font-size:18px; font-weight:600; color:#111827; line-height:1.4;\">\n                Incident #{{incident_id}} needs your review\n              </h1>\n              <p style=\"margin:0 0 20px 0; font-size:14px; color:#4b5563; line-height:1.5;\">\n                Submitted by <strong style=\"color:#111827;\">{{source_user_name}}</strong>\n              </p>\n              <!-- Info Card -->\n              <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" style=\"background-color:#f9fafb; border-radius:6px; margin-bottom:24px;\">\n                <tr>\n                  <td style=\"padding:16px;\">\n                    <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\">\n                      <tr>\n                        <td style=\"padding:6px 0; font-size:13px;\">\n                          <span style=\"color:#6b7280;\">Type</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-size:13px; color:#111827; text-align:right;\">\n                          {{incident_type}}\n                        </td>\n                      </tr>\n                      <tr>\n                        <td style=\"padding:6px 0; font-size:13px; border-top:1px solid #e5e7eb;\">\n                          <span style=\"color:#6b7280;\">Location</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-size:13px; color:#111827; text-align:right; border-top:1px solid #e5e7eb;\">\n                          {{incident_location}}\n                        </td>\n                      </tr>\n                      <tr>\n                        <td style=\"padding:6px 0; font-size:13px; border-top:1px solid #e5e7eb;\">\n                          <span style=\"color:#6b7280;\">Occurred</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-size:13px; color:#111827; text-align:right; border-top:1px solid #e5e7eb;\">\n                          {{date incident_occurred_at \"%m/%d/%y %I:%M %p\" incident_timezone}}\n                        </td>\n                      </tr>\n                    </table>\n                  </td>\n                </tr>\n              </table>\n              <!-- CTA Button -->\n              <table role=\"presentation\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" align=\"center\">\n                <tr>\n                  <td style=\"border-radius:6px; background-color:#1e3a5f;\">\n                    <a href=\"{{incident_url}}\" target=\"_blank\" style=\"display:inline-block; padding:12px 24px; font-size:14px; font-weight:500; color:#ffffff; text-decoration:none;\">\n                      Review Incident\n                    </a>\n                  </td>\n                </tr>\n              </table>\n            </td>\n          </tr>\n          <!-- Footer -->\n          <tr>\n            <td style=\"padding:16px 32px 24px 32px; border-top:1px solid #e5e7eb;\">\n              <p style=\"margin:0; font-size:12px; color:#9ca3af; line-height:1.5;\">\n                This is an automated message from Current. Please do not reply.\n              </p>\n              <p style=\"margin:8px 0 0 0; font-size:11px; color:#9ca3af;\">\n                Odo Library System\n              </p>\n            </td>\n          </tr>\n        </table>\n      </td>\n    </tr>\n  </table>\n</body>\n</html>",
    "sample_data": {
      "incident_id": "13579",
      "incident_url": "https://current.example.org/incident-tracker/incidents/13579",
      "incident_type": "Patron Behavior",
      "source_user_name": "Jane Smith",
      "incident_location": "Main Street Branch",
      "incident_timezone": "America/Los_Angeles",
      "incident_occurred_at": "2026-01-23T14:45:00-0800"
    },
    "is_active": true
  },
  {
    "code": "incident-review-reopened",
    "name": "Incident Review Reopened",
    "description": "Notification when an incident has been reopened",
    "subject_template": "Incident #{{incident_id}} has been reopened",
    "body_template": "Reopened by {{source_user_name}}. Review required.",
    "body_template_html": "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n  <meta charset=\"UTF-8\">\n  <meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">\n  <meta name=\"color-scheme\" content=\"light dark\">\n  <title>Incident #{{incident_id}} has been reopened</title>\n  <!--[if mso]>\n  <noscript>\n    <xml>\n      <o:OfficeDocumentSettings>\n        <o:PixelsPerInch>96</o:PixelsPerInch>\n      </o:OfficeDocumentSettings>\n    </xml>\n  </noscript>\n  <![endif]-->\n</head>\n<body style=\"margin:0; padding:0; background-color:#f5f5f5; font-family:-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif;\">\n  <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" style=\"background-color:#f5f5f5;\">\n    <tr>\n      <td align=\"center\" style=\"padding:24px 16px;\">\n        <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" style=\"max-width:520px; background-color:#ffffff; border-radius:8px; box-shadow:0 1px 3px rgba(0,0,0,0.08);\">\n          <!-- Header -->\n          <tr>\n            <td style=\"padding:24px 32px 16px 32px; border-bottom:1px solid #e5e7eb;\">\n              <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\">\n                <tr>\n                  <td>\n                    <span style=\"font-size:20px; font-weight:600; color:#1e3a5f; letter-spacing:-0.3px;\">Current</span>\n                    <span style=\"font-size:12px; color:#6b7280; margin-left:8px;\">by Odo Library System</span>\n                  </td>\n                </tr>\n              </table>\n            </td>\n          </tr>\n          <!-- Content -->\n          <tr>\n            <td style=\"padding:24px 32px;\">\n              <h1 style=\"margin:0 0 20px 0; font-size:18px; font-weight:600; color:#111827; line-height:1.4;\">\n                Incident #{{incident_id}} has been reopened\n              </h1>\n              <p style=\"margin:0 0 20px 0; font-size:14px; color:#4b5563; line-height:1.5;\">\n                Reopened by <strong style=\"color:#111827;\">{{source_user_name}}</strong>. This incident requires review.\n              </p>\n              <!-- Info Card -->\n              <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" style=\"background-color:#f9fafb; border-radius:6px; margin-bottom:24px;\">\n                <tr>\n                  <td style=\"padding:16px;\">\n                    <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\">\n                      <tr>\n                        <td style=\"padding:6px 0; font-size:13px;\">\n                          <span style=\"color:#6b7280;\">Type</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-size:13px; color:#111827; text-align:right;\">\n                          {{incident_type}}\n                        </td>\n                      </tr>\n                      <tr>\n                        <td style=\"padding:6px 0; font-size:13px; border-top:1px solid #e5e7eb;\">\n                          <span style=\"color:#6b7280;\">Location</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-size:13px; color:#111827; text-align:right; border-top:1px solid #e5e7eb;\">\n                          {{incident_location}}\n                        </td>\n                      </tr>\n                      <tr>\n                        <td style=\"padding:6px 0; font-size:13px; border-top:1px solid #e5e7eb;\">\n                          <span style=\"color:#6b7280;\">Occurred</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-size:13px; color:#111827; text-align:right; border-top:1px solid #e5e7eb;\">\n                          {{date incident_occurred_at \"%m/%d/%y %I:%M %p\" incident_timezone}}\n                        </td>\n                      </tr>\n                    </table>\n                  </td>\n                </tr>\n              </table>\n              <!-- CTA Button -->\n              <table role=\"presentation\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" align=\"center\">\n                <tr>\n                  <td style=\"border-radius:6px; background-color:#1e3a5f;\">\n                    <a href=\"{{incident_url}}\" target=\"_blank\" style=\"display:inline-block; padding:12px 24px; font-size:14px; font-weight:500; color:#ffffff; text-decoration:none;\">\n                      Review Incident\n                    </a>\n                  </td>\n                </tr>\n              </table>\n            </td>\n          </tr>\n          <!-- Footer -->\n          <tr>\n            <td style=\"padding:16px 32px 24px 32px; border-top:1px solid #e5e7eb;\">\n              <p style=\"margin:0; font-size:12px; color:#9ca3af; line-height:1.5;\">\n                This is an automated message from Current. Please do not reply.\n              </p>\n              <p style=\"margin:8px 0 0 0; font-size:11px; color:#9ca3af;\">\n                Odo Library System\n              </p>\n            </td>\n          </tr>\n        </table>\n      </td>\n    </tr>\n  </table>\n</body>\n</html>",
    "sample_data": {
      "incident_id": "13579",
      "incident_url": "https://current.example.org/incident-tracker/incidents/13579",
      "incident_type": "Patron Behavior",
      "source_user_name": "Jane Smith",
      "incident_location": "Main Street Branch",
      "incident_timezone": "America/Los_Angeles",
      "incident_occurred_at": "2026-01-23T14:45:00-0800"
    },
    "is_active": true
  },
  {
    "code": "incident-review-returned",
    "name": "Incident Review Returned",
    "description": "Notification when an incident has been returned for edits",
    "subject_template": "Incident #{{incident_id}} has been returned",
    "body_template": "Returned by {{source_user_name}}. Please review and resubmit.",
    "body_template_html": "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n  <meta charset=\"UTF-8\">\n  <meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">\n  <meta name=\"color-scheme\" content=\"light dark\">\n  <title>Incident #{{incident_id}} has been returned</title>\n  <!--[if mso]>\n  <noscript>\n    <xml>\n      <o:OfficeDocumentSettings>\n        <o:PixelsPerInch>96</o:PixelsPerInch>\n      </o:OfficeDocumentSettings>\n    </xml>\n  </noscript>\n  <![endif]-->\n</head>\n<body style=\"margin:0; padding:0; background-color:#f5f5f5; font-family:-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif;\">\n  <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" style=\"background-color:#f5f5f5;\">\n    <tr>\n      <td align=\"center\" style=\"padding:24px 16px;\">\n        <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" style=\"max-width:520px; background-color:#ffffff; border-radius:8px; box-shadow:0 1px 3px rgba(0,0,0,0.08);\">\n          <!-- Header -->\n          <tr>\n            <td style=\"padding:24px 32px 16px 32px; border-bottom:1px solid #e5e7eb;\">\n              <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\">\n                <tr>\n                  <td>\n                    <span style=\"font-size:20px; font-weight:600; color:#1e3a5f; letter-spacing:-0.3px;\">Current</span>\n                    <span style=\"font-size:12px; color:#6b7280; margin-left:8px;\">by Odo Library System</span>\n                  </td>\n                </tr>\n              </table>\n            </td>\n          </tr>\n          <!-- Content -->\n          <tr>\n            <td style=\"padding:24px 32px;\">\n              <h1 style=\"margin:0 0 20px 0; font-size:18px; font-weight:600; color:#111827; line-height:1.4;\">\n                Incident #{{incident_id}} has been returned\n              </h1>\n              <p style=\"margin:0 0 20px 0; font-size:14px; color:#4b5563; line-height:1.5;\">\n                Returned by <strong style=\"color:#111827;\">{{source_user_name}}</strong>. Please review the feedback and resubmit.\n              </p>\n              <!-- Info Card -->\n              <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" style=\"background-color:#f9fafb; border-radius:6px; margin-bottom:24px;\">\n                <tr>\n                  <td style=\"padding:16px;\">\n                    <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\">\n                      <tr>\n                        <td style=\"padding:6px 0; font-size:13px;\">\n                          <span style=\"color:#6b7280;\">Type</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-size:13px; color:#111827; text-align:right;\">\n                          {{incident_type}}\n                        </td>\n                      </tr>\n                      <tr>\n                        <td style=\"padding:6px 0; font-size:13px; border-top:1px solid #e5e7eb;\">\n                          <span style=\"color:#6b7280;\">Location</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-size:13px; color:#111827; text-align:right; border-top:1px solid #e5e7eb;\">\n                          {{incident_location}}\n                        </td>\n                      </tr>\n                      <tr>\n                        <td style=\"padding:6px 0; font-size:13px; border-top:1px solid #e5e7eb;\">\n                          <span style=\"color:#6b7280;\">Occurred</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-size:13px; color:#111827; text-align:right; border-top:1px solid #e5e7eb;\">\n                          {{date incident_occurred_at \"%m/%d/%y %I:%M %p\" incident_timezone}}\n                        </td>\n                      </tr>\n                    </table>\n                  </td>\n                </tr>\n              </table>\n              <!-- CTA Button -->\n              <table role=\"presentation\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" align=\"center\">\n                <tr>\n                  <td style=\"border-radius:6px; background-color:#1e3a5f;\">\n                    <a href=\"{{incident_url}}\" target=\"_blank\" style=\"display:inline-block; padding:12px 24px; font-size:14px; font-weight:500; color:#ffffff; text-decoration:none;\">\n                      View Incident\n                    </a>\n                  </td>\n                </tr>\n              </table>\n            </td>\n          </tr>\n          <!-- Footer -->\n          <tr>\n            <td style=\"padding:16px 32px 24px 32px; border-top:1px solid #e5e7eb;\">\n              <p style=\"margin:0; font-size:12px; color:#9ca3af; line-height:1.5;\">\n                This is an automated message from Current. Please do not reply.\n              </p>\n              <p style=\"margin:8px 0 0 0; font-size:11px; color:#9ca3af;\">\n                Odo Library System\n              </p>\n            </td>\n          </tr>\n        </table>\n      </td>\n    </tr>\n  </table>\n</body>\n</html>",
    "sample_data": {
      "incident_id": "13579",
      "incident_url": "https://current.example.org/incident-tracker/incidents/13579",
      "incident_type": "Patron Behavior",
      "source_user_name": "Jane Smith",
      "incident_location": "Main Street Branch",
      "incident_timezone": "America/Los_Angeles",
      "incident_occurred_at": "2026-01-23T14:45:00-0800"
    },
    "is_active": true
  },
  {
    "code": "patron-ban-created",
    "name": "Patron Ban Created",
    "description": "Notification sent to region staff when a patron ban is created",
    "subject_template": "New ban created at {{location_name}}",
    "body_template": "A ban has been created at {{location_name}}.",
    "body_template_html": "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n  <meta charset=\"UTF-8\">\n  <meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">\n  <meta name=\"color-scheme\" content=\"light dark\">\n  <title>New Patron Ban</title>\n  <!--[if mso]>\n  <noscript>\n    <xml>\n      <o:OfficeDocumentSettings>\n        <o:PixelsPerInch>96</o:PixelsPerInch>\n      </o:OfficeDocumentSettings>\n    </xml>\n  </noscript>\n  <![endif]-->\n</head>\n<body style=\"margin:0; padding:0; background-color:#f5f5f5; font-family:Segoe UI, Roboto, Helvetica Neue, Helvetica, Arial, sans-serif;\">\n  <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" style=\"background-color:#f5f5f5;\">\n    <tr>\n      <td align=\"center\" style=\"padding:24px 16px;\">\n        <table role=\"presentation\" width=\"520\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" style=\"max-width:520px; background-color:#ffffff;\">\n          <tr>\n            <td style=\"padding:24px 32px 16px 32px; border-bottom:1px solid #e5e7eb;\">\n              <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\">\n                <tr>\n                  <td>\n                    <span style=\"font-family:Segoe UI, Arial, sans-serif; font-size:20px; font-weight:600; color:#1e3a5f;\">Current</span>\n                    <span style=\"font-family:Segoe UI, Arial, sans-serif; font-size:12px; color:#6b7280; margin-left:8px;\">by Odo Library System</span>\n                  </td>\n                </tr>\n              </table>\n            </td>\n          </tr>\n          <tr>\n            <td style=\"padding:24px 32px;\">\n              <h1 style=\"margin:0 0 20px 0; font-family:Segoe UI, Arial, sans-serif; font-size:18px; font-weight:600; color:#111827; line-height:1.4;\">\n                New Patron Ban\n              </h1>\n              <p style=\"margin:0 0 20px 0; font-family:Segoe UI, Arial, sans-serif; font-size:14px; color:#4b5563; line-height:1.5;\">\n                A ban has been created at <strong style=\"color:#111827;\">{{location_name}}</strong>.\n              </p>\n              <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" style=\"background-color:#f9fafb; margin-bottom:24px;\">\n                <tr>\n                  <td style=\"padding:16px;\">\n                    <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\">\n                      <tr>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px;\">\n                          <span style=\"color:#6b7280;\">Location</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px; color:#111827; text-align:right;\">\n                          {{location_name}}\n                        </td>\n                      </tr>\n                      <tr>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px; border-top:1px solid #e5e7eb;\">\n                          <span style=\"color:#6b7280;\">Duration</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px; color:#111827; text-align:right; border-top:1px solid #e5e7eb;\">\n                          {{duration}}\n                        </td>\n                      </tr>\n                      <tr>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px; border-top:1px solid #e5e7eb;\">\n                          <span style=\"color:#6b7280;\">Start Date</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px; color:#111827; text-align:right; border-top:1px solid #e5e7eb;\">\n                          {{date start_date \"%b %d, %Y\" timezone}}\n                        </td>\n                      </tr>\n                      <tr>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px; border-top:1px solid #e5e7eb;\">\n                          <span style=\"color:#6b7280;\">Lift Date</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px; color:#111827; text-align:right; border-top:1px solid #e5e7eb;\">\n                          {{#if lift_date}}{{date lift_date \"%b %d, %Y\" timezone}}{{else}}Indefinite{{/if}}\n                        </td>\n                      </tr>\n                    </table>\n                  </td>\n                </tr>\n              </table>\n              <table role=\"presentation\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" align=\"center\" style=\"margin:0 auto;\">\n                <tr>\n                  <td align=\"center\" bgcolor=\"#1e3a5f\" style=\"background-color:#1e3a5f; padding:12px 24px; border-radius:6px; -webkit-border-radius:6px; -moz-border-radius:6px;\">\n                    <a href=\"{{incident_url}}\" target=\"_blank\" style=\"font-family:Segoe UI, Arial, sans-serif; font-size:14px; font-weight:600; color:#ffffff; text-decoration:none; display:inline-block; mso-line-height-rule:exactly; line-height:20px;\">\n                      <span style=\"color:#ffffff;\">View Incident</span>\n                    </a>\n                  </td>\n                </tr>\n              </table>\n            </td>\n          </tr>\n          <tr>\n            <td style=\"padding:16px 32px 24px 32px; border-top:1px solid #e5e7eb;\">\n              <p style=\"margin:0; font-family:Segoe UI, Arial, sans-serif; font-size:12px; color:#9ca3af; line-height:1.5;\">\n                This is an automated message from Current. Please do not reply.\n              </p>\n              <p style=\"margin:8px 0 0 0; font-family:Segoe UI, Arial, sans-serif; font-size:11px; color:#9ca3af;\">\n                Odo Library System\n              </p>\n            </td>\n          </tr>\n        </table>\n      </td>\n    </tr>\n  </table>\n</body>\n</html>",
    "sample_data": {
      "duration": "30 days",
      "timezone": "America/Los_Angeles",
      "lift_date": "2026-02-14T00:00:00-08:00",
      "start_date": "2026-01-15T00:00:00-08:00",
      "incident_url": "https://current.example.org/incident-tracker/incidents/456",
      "location_name": "Main Street Branch"
    },
    "is_active": true
  },
  {
    "code": "patron-trespass-created",
    "name": "Patron Trespass Created",
    "description": "Notification sent to region staff when a patron trespass is created",
    "subject_template": "New trespass created at {{location_name}}",
    "body_template": "A trespass has been created at {{location_name}}.",
    "body_template_html": "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n  <meta charset=\"UTF-8\">\n  <meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">\n  <meta name=\"color-scheme\" content=\"light dark\">\n  <title>New Patron Trespass</title>\n  <!--[if mso]>\n  <noscript>\n    <xml>\n      <o:OfficeDocumentSettings>\n        <o:PixelsPerInch>96</o:PixelsPerInch>\n      </o:OfficeDocumentSettings>\n    </xml>\n  </noscript>\n  <![endif]-->\n</head>\n<body style=\"margin:0; padding:0; background-color:#f5f5f5; font-family:Segoe UI, Roboto, Helvetica Neue, Helvetica, Arial, sans-serif;\">\n  <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" style=\"background-color:#f5f5f5;\">\n    <tr>\n      <td align=\"center\" style=\"padding:24px 16px;\">\n        <table role=\"presentation\" width=\"520\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" style=\"max-width:520px; background-color:#ffffff;\">\n          <tr>\n            <td style=\"padding:24px 32px 16px 32px; border-bottom:1px solid #e5e7eb;\">\n              <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\">\n                <tr>\n                  <td>\n                    <span style=\"font-family:Segoe UI, Arial, sans-serif; font-size:20px; font-weight:600; color:#1e3a5f;\">Current</span>\n                    <span style=\"font-family:Segoe UI, Arial, sans-serif; font-size:12px; color:#6b7280; margin-left:8px;\">by Odo Library System</span>\n                  </td>\n                </tr>\n              </table>\n            </td>\n          </tr>\n          <tr>\n            <td style=\"padding:24px 32px;\">\n              <h1 style=\"margin:0 0 20px 0; font-family:Segoe UI, Arial, sans-serif; font-size:18px; font-weight:600; color:#111827; line-height:1.4;\">\n                New Patron Trespass\n              </h1>\n              <p style=\"margin:0 0 20px 0; font-family:Segoe UI, Arial, sans-serif; font-size:14px; color:#4b5563; line-height:1.5;\">\n                A trespass has been created at <strong style=\"color:#111827;\">{{location_name}}</strong>.\n              </p>\n              <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" style=\"background-color:#f9fafb; margin-bottom:24px;\">\n                <tr>\n                  <td style=\"padding:16px;\">\n                    <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\">\n                      <tr>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px;\">\n                          <span style=\"color:#6b7280;\">Location</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px; color:#111827; text-align:right;\">\n                          {{location_name}}\n                        </td>\n                      </tr>\n                      <tr>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px; border-top:1px solid #e5e7eb;\">\n                          <span style=\"color:#6b7280;\">Duration</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px; color:#111827; text-align:right; border-top:1px solid #e5e7eb;\">\n                          {{duration}}\n                        </td>\n                      </tr>\n                      <tr>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px; border-top:1px solid #e5e7eb;\">\n                          <span style=\"color:#6b7280;\">Start Date</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px; color:#111827; text-align:right; border-top:1px solid #e5e7eb;\">\n                          {{date start_date \"%b %d, %Y\" timezone}}\n                        </td>\n                      </tr>\n                      <tr>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px; border-top:1px solid #e5e7eb;\">\n                          <span style=\"color:#6b7280;\">Lift Date</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px; color:#111827; text-align:right; border-top:1px solid #e5e7eb;\">\n                          {{#if lift_date}}{{date lift_date \"%b %d, %Y\" timezone}}{{else}}Indefinite{{/if}}\n                        </td>\n                      </tr>\n                    </table>\n                  </td>\n                </tr>\n              </table>\n              <table role=\"presentation\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" align=\"center\" style=\"margin:0 auto;\">\n                <tr>\n                  <td align=\"center\" bgcolor=\"#1e3a5f\" style=\"background-color:#1e3a5f; padding:12px 24px; border-radius:6px; -webkit-border-radius:6px; -moz-border-radius:6px;\">\n                    <a href=\"{{incident_url}}\" target=\"_blank\" style=\"font-family:Segoe UI, Arial, sans-serif; font-size:14px; font-weight:600; color:#ffffff; text-decoration:none; display:inline-block; mso-line-height-rule:exactly; line-height:20px;\">\n                      <span style=\"color:#ffffff;\">View Incident</span>\n                    </a>\n                  </td>\n                </tr>\n              </table>\n            </td>\n          </tr>\n          <tr>\n            <td style=\"padding:16px 32px 24px 32px; border-top:1px solid #e5e7eb;\">\n              <p style=\"margin:0; font-family:Segoe UI, Arial, sans-serif; font-size:12px; color:#9ca3af; line-height:1.5;\">\n                This is an automated message from Current. Please do not reply.\n              </p>\n              <p style=\"margin:8px 0 0 0; font-family:Segoe UI, Arial, sans-serif; font-size:11px; color:#9ca3af;\">\n                Odo Library System\n              </p>\n            </td>\n          </tr>\n        </table>\n      </td>\n    </tr>\n  </table>\n</body>\n</html>",
    "sample_data": {
      "duration": "30 days",
      "timezone": "America/Los_Angeles",
      "lift_date": null,
      "start_date": "2026-01-15T00:00:00-08:00",
      "incident_url": "https://current.example.org/incident-tracker/incidents/456",
      "location_name": "Main Street Branch"
    },
    "is_active": true
  },
  {
    "code": "patron-ban-moved",
    "name": "Patron Ban Location Changed",
    "description": "Notification sent to region staff at the old and new locations when a ban or trespass moves with its incident",
    "subject_template": "{{ban_type}} moved from {{from_location}} to {{to_location}}",
    "body_template": "{{moved_by}} moved incident #{{incident_id}} from {{from_location}} to {{to_location}}. The {{ban_kind}} now applies at {{to_location}}. Letters printed before the move still name {{from_location}}; a new letter is needed for the new location.",
    "body_template_html": "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n  <meta charset=\"UTF-8\">\n  <meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">\n  <meta name=\"color-scheme\" content=\"light dark\">\n  <title>{{ban_type}} Location Changed</title>\n  <!--[if mso]>\n  <noscript>\n    <xml>\n      <o:OfficeDocumentSettings>\n        <o:PixelsPerInch>96</o:PixelsPerInch>\n      </o:OfficeDocumentSettings>\n    </xml>\n  </noscript>\n  <![endif]-->\n</head>\n<body style=\"margin:0; padding:0; background-color:#f5f5f5; font-family:Segoe UI, Roboto, Helvetica Neue, Helvetica, Arial, sans-serif;\">\n  <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" style=\"background-color:#f5f5f5;\">\n    <tr>\n      <td align=\"center\" style=\"padding:24px 16px;\">\n        <table role=\"presentation\" width=\"520\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" style=\"max-width:520px; background-color:#ffffff;\">\n          <tr>\n            <td style=\"padding:24px 32px 16px 32px; border-bottom:1px solid #e5e7eb;\">\n              <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\">\n                <tr>\n                  <td>\n                    <span style=\"font-family:Segoe UI, Arial, sans-serif; font-size:20px; font-weight:600; color:#1e3a5f;\">Current</span>\n                    <span style=\"font-family:Segoe UI, Arial, sans-serif; font-size:12px; color:#6b7280; margin-left:8px;\">by Odo Library System</span>\n                  </td>\n                </tr>\n              </table>\n            </td>\n          </tr>\n          <tr>\n            <td style=\"padding:24px 32px;\">\n              <h1 style=\"margin:0 0 20px 0; font-family:Segoe UI, Arial, sans-serif; font-size:18px; font-weight:600; color:#111827; line-height:1.4;\">\n                {{ban_type}} Location Changed\n              </h1>\n              <p style=\"margin:0 0 20px 0; font-family:Segoe UI, Arial, sans-serif; font-size:14px; color:#4b5563; line-height:1.5;\">\n                {{moved_by}} moved incident #{{incident_id}} from <strong style=\"color:#111827;\">{{from_location}}</strong> to <strong style=\"color:#111827;\">{{to_location}}</strong>. The {{ban_kind}} moved with it and now applies at {{to_location}}. Letters printed before the move still name {{from_location}}; a new letter is needed for the new location.\n              </p>\n              <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" style=\"background-color:#f9fafb; margin-bottom:24px;\">\n                <tr>\n                  <td style=\"padding:16px;\">\n                    <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\">\n                      <tr>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px;\">\n                          <span style=\"color:#6b7280;\">Previous Location</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px; color:#111827; text-align:right;\">\n                          {{from_location}}\n                        </td>\n                      </tr>\n                      <tr>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px; border-top:1px solid #e5e7eb;\">\n                          <span style=\"color:#6b7280;\">New Location</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px; color:#111827; text-align:right; border-top:1px solid #e5e7eb;\">\n                          {{to_location}}\n                        </td>\n                      </tr>\n                      <tr>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px; border-top:1px solid #e5e7eb;\">\n                          <span style=\"color:#6b7280;\">Lift Date</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px; color:#111827; text-align:right; border-top:1px solid #e5e7eb;\">\n                          {{#if lift_date}}{{date lift_date \"%b %d, %Y\" timezone}}{{else}}Indefinite{{/if}}\n                        </td>\n                      </tr>\n                    </table>\n                  </td>\n                </tr>\n              </table>\n              <table role=\"presentation\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" align=\"center\" style=\"margin:0 auto;\">\n                <tr>\n                  <td align=\"center\" bgcolor=\"#1e3a5f\" style=\"background-color:#1e3a5f; padding:12px 24px; border-radius:6px; -webkit-border-radius:6px; -moz-border-radius:6px;\">\n                    <a href=\"{{incident_url}}\" target=\"_blank\" style=\"font-family:Segoe UI, Arial, sans-serif; font-size:14px; font-weight:600; color:#ffffff; text-decoration:none; display:inline-block; mso-line-height-rule:exactly; line-height:20px;\">\n                      <span style=\"color:#ffffff;\">View Incident</span>\n                    </a>\n                  </td>\n                </tr>\n              </table>\n            </td>\n          </tr>\n          <tr>\n            <td style=\"padding:16px 32px 24px 32px; border-top:1px solid #e5e7eb;\">\n              <p style=\"margin:0; font-family:Segoe UI, Arial, sans-serif; font-size:12px; color:#9ca3af; line-height:1.5;\">\n                This is an automated message from Current. Please do not reply.\n              </p>\n              <p style=\"margin:8px 0 0 0; font-family:Segoe UI, Arial, sans-serif; font-size:11px; color:#9ca3af;\">\n                Odo Library System\n              </p>\n            </td>\n          </tr>\n        </table>\n      </td>\n    </tr>\n  </table>\n</body>\n</html>",
    "sample_data": {
      "ban_type": "Ban",
      "ban_kind": "ban",
      "moved_by": "Jane Smith",
      "incident_id": "456",
      "from_location": "Main Street Branch",
      "to_location": "Hilltop Branch",
      "lift_date": "2026-02-14T00:00:00-08:00",
      "timezone": "America/Los_Angeles",
      "incident_url": "https://current.example.org/incident-tracker/incidents/456"
    },
    "is_active": true
  },
  {
    "code": "shift-note-created",
    "name": "Communication Log Entry Created",
    "description": "Notification sent to email groups routed to the entry's location when a communication log entry is created",
    "subject_template": "New communication log entry at {{location_name}}",
    "body_template": "A new {{note_type}} entry was added to the communication log at {{location_name}} by {{author_name}}.",
    "body_template_html": "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n  <meta charset=\"UTF-8\">\n  <meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">\n  <meta name=\"color-scheme\" content=\"light dark\">\n  <title>New Communication Log Entry</title>\n  <!--[if mso]>\n  <noscript>\n    <xml>\n      <o:OfficeDocumentSettings>\n        <o:PixelsPerInch>96</o:PixelsPerInch>\n      </o:OfficeDocumentSettings>\n    </xml>\n  </noscript>\n  <![endif]-->\n</head>\n<body style=\"margin:0; padding:0; background-color:#f5f5f5; font-family:Segoe UI, Roboto, Helvetica Neue, Helvetica, Arial, sans-serif;\">\n  <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" style=\"background-color:#f5f5f5;\">\n    <tr>\n      <td align=\"center\" style=\"padding:24px 16px;\">\n        <table role=\"presentation\" width=\"520\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" style=\"max-width:520px; background-color:#ffffff;\">\n          <tr>\n            <td style=\"padding:24px 32px 16px 32px; border-bottom:1px solid #e5e7eb;\">\n              <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\">\n                <tr>\n                  <td>\n                    <span style=\"font-family:Segoe UI, Arial, sans-serif; font-size:20px; font-weight:600; color:#1e3a5f;\">Current</span>\n                    <span style=\"font-family:Segoe UI, Arial, sans-serif; font-size:12px; color:#6b7280; margin-left:8px;\">by Odo Library System</span>\n                  </td>\n                </tr>\n              </table>\n            </td>\n          </tr>\n          <tr>\n            <td style=\"padding:24px 32px;\">\n              <h1 style=\"margin:0 0 20px 0; font-family:Segoe UI, Arial, sans-serif; font-size:18px; font-weight:600; color:#111827; line-height:1.4;\">\n                New Communication Log Entry\n              </h1>\n              <p style=\"margin:0 0 20px 0; font-family:Segoe UI, Arial, sans-serif; font-size:14px; color:#4b5563; line-height:1.5;\">\n                A new entry was added to the communication log at <strong style=\"color:#111827;\">{{location_name}}</strong>.\n              </p>\n              <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" style=\"background-color:#f9fafb; margin-bottom:24px;\">\n                <tr>\n                  <td style=\"padding:16px;\">\n                    <table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\">\n                      <tr>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px;\">\n                          <span style=\"color:#6b7280;\">Location</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px; color:#111827; text-align:right;\">\n                          {{location_name}}\n                        </td>\n                      </tr>\n                      <tr>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px; border-top:1px solid #e5e7eb;\">\n                          <span style=\"color:#6b7280;\">Entry Type</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px; color:#111827; text-align:right; border-top:1px solid #e5e7eb;\">\n                          {{note_type}}\n                        </td>\n                      </tr>\n                      <tr>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px; border-top:1px solid #e5e7eb;\">\n                          <span style=\"color:#6b7280;\">Logged By</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px; color:#111827; text-align:right; border-top:1px solid #e5e7eb;\">\n                          {{author_name}}\n                        </td>\n                      </tr>\n                      <tr>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px; border-top:1px solid #e5e7eb;\">\n                          <span style=\"color:#6b7280;\">Occurred</span>\n                        </td>\n                        <td style=\"padding:6px 0; font-family:Segoe UI, Arial, sans-serif; font-size:13px; color:#111827; text-align:right; border-top:1px solid #e5e7eb;\">\n                          {{date occurred_at \"%b %d, %Y %-I:%M %p\" timezone}}\n                        </td>\n                      </tr>\n                    </table>\n                  </td>\n                </tr>\n              </table>\n              <table role=\"presentation\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" align=\"center\" style=\"margin:0 auto;\">\n                <tr>\n                  <td align=\"center\" bgcolor=\"#1e3a5f\" style=\"background-color:#1e3a5f; padding:12px 24px; border-radius:6px; -webkit-border-radius:6px; -moz-border-radius:6px;\">\n                    <a href=\"{{log_url}}\" target=\"_blank\" style=\"font-family:Segoe UI, Arial, sans-serif; font-size:14px; font-weight:600; color:#ffffff; text-decoration:none; display:inline-block; mso-line-height-rule:exactly; line-height:20px;\">\n                      <span style=\"color:#ffffff;\">View Communication Log</span>\n                    </a>\n                  </td>\n                </tr>\n              </table>\n            </td>\n          </tr>\n          <tr>\n            <td style=\"padding:16px 32px 24px 32px; border-top:1px solid #e5e7eb;\">\n              <p style=\"margin:0; font-family:Segoe UI, Arial, sans-serif; font-size:12px; color:#9ca3af; line-height:1.5;\">\n                This is an automated message from Current. Please do not reply.\n              </p>\n              <p style=\"margin:8px 0 0 0; font-family:Segoe UI, Arial, sans-serif; font-size:11px; color:#9ca3af;\">\n                Odo Library System\n              </p>\n            </td>\n          </tr>\n        </table>\n      </td>\n    </tr>\n  </table>\n</body>\n</html>",
    "sample_data": {
      "location_name": "Main Street Branch",
      "timezone": "America/Los_Angeles",
      "note_type": "Behavior",
      "author_name": "Pat Example",
      "occurred_at": "2026-01-15T14:30:00-08:00",
      "log_url": "https://current.example.org/incident-tracker/shift-notes",
      "action_url": "/shift-notes"
    },
    "is_active": true
  }
]$templates$::jsonb) AS t (
        code text, name text, description text, subject_template text,
        body_template text, body_template_html text, sample_data jsonb,
        is_active boolean)
ON CONFLICT (code) DO NOTHING;

COMMIT;

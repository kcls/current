-- Verify current-odo:001_current_registration on pg
--
-- Structure only: the columns the deploy writes. Not the rows: an admin
-- can edit or delete any of them in odo-admin afterwards, and verify
-- must keep passing when they do.

BEGIN;

SELECT code, description FROM authz.permission WHERE FALSE;
SELECT code, label, description FROM authz.role WHERE FALSE;
SELECT role, perm, min_depth FROM authz.role_permission WHERE FALSE;
SELECT path, read_perm, write_perm, entity_type, category, description
  FROM asset.directory WHERE FALSE;
SELECT code, name, description, org_unit, subject_template, body_template,
       body_template_html, sample_data, is_active, created_by
  FROM notification.template WHERE FALSE;

ROLLBACK;

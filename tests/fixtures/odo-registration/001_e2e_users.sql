-- Current's e2e test users, in odo's database. Applied from this
-- checkout by odo's manage-database.sh deploy-test-registration, after
-- deploy-registration (their roles) and odo's demo data (the MAIN unit).
--
-- They are Current's own accounts, with pinned e2e00000-...-02xx uuids:
-- no grants on the platform's e2e.* users, so the odo and Current suites
-- never interact. tests/fixtures/001_e2e_review_chain.sql, in Current's
-- database, refers to them by uuid. All log in locally with test123!.
--
--   e2e.current.coord    ...0201  incident-coordinator, -manager, -staff @ OLS
--   e2e.current.manager  ...0202  incident-manager @ MAIN, incident-staff @ OLS
--   e2e.current.admin    ...0203  incident-admin @ OLS
--   e2e.current.staff    ...0204  incident-staff @ OLS
--   e2e.current.data     ...0205  incident-data @ OLS
--
-- Idempotent: safe to re-run (resets passwords and role assignments).

BEGIN;

DO $$
BEGIN
    IF (SELECT count(*) FROM authz.role
         WHERE code IN ('incident-coordinator', 'incident-manager', 'incident-staff',
                        'incident-admin', 'incident-data')) < 5 THEN
        RAISE EXCEPTION 'Current''s incident-* roles are missing from odo''s database'
            USING HINT = 'Run scripts/manage-database.sh deploy-registration first.';
    END IF;
    IF (SELECT count(*) FROM org.unit
         WHERE code IN ('OLS', 'MAIN') AND deleted_at IS NULL) < 2 THEN
        RAISE EXCEPTION 'Org units OLS and MAIN are missing from odo''s database'
            USING HINT = 'These fixtures expect odo''s demo data (manage-database.sh deploy-demo, from odo).';
    END IF;
END $$;

-- Upsert by username (partial unique index over live users). Users are
-- never hard-deleted, so re-runs update in place. display_name comes from
-- a trigger.
INSERT INTO auth.usr (username, email, auth_method, status, first_given_name, family_name, uuid)
VALUES
    ('e2e.current.coord', 'e2e.current.coord@current.example.org', 'local', 'active',
     'E2E', 'Coordinator', 'e2e00000-0000-4000-a000-000000000201'),
    ('e2e.current.manager', 'e2e.current.manager@current.example.org', 'local', 'active',
     'E2E', 'Manager', 'e2e00000-0000-4000-a000-000000000202'),
    ('e2e.current.admin', 'e2e.current.admin@current.example.org', 'local', 'active',
     'E2E', 'Admin', 'e2e00000-0000-4000-a000-000000000203'),
    ('e2e.current.staff', 'e2e.current.staff@current.example.org', 'local', 'active',
     'E2E', 'Staff', 'e2e00000-0000-4000-a000-000000000204'),
    ('e2e.current.data', 'e2e.current.data@current.example.org', 'local', 'active',
     'E2E', 'Data', 'e2e00000-0000-4000-a000-000000000205')
ON CONFLICT (username) WHERE deleted_at IS NULL DO UPDATE SET
    email = EXCLUDED.email,
    auth_method = EXCLUDED.auth_method,
    status = EXCLUDED.status,
    first_given_name = EXCLUDED.first_given_name,
    family_name = EXCLUDED.family_name,
    uuid = EXCLUDED.uuid;

-- Reset passwords to test123!.
DELETE FROM auth.local_account
 WHERE usr IN (SELECT id FROM auth.usr
                WHERE uuid::text LIKE 'e2e00000-0000-4000-a000-0000000002__');

INSERT INTO auth.local_account (usr, password_hash)
SELECT id, crypt('test123!', gen_salt('bf'))
  FROM auth.usr
 WHERE uuid::text LIKE 'e2e00000-0000-4000-a000-0000000002__';

-- Reset role assignments to exactly the fixture set.
DELETE FROM authz.usr_role_org_map
 WHERE usr IN (SELECT id FROM auth.usr
                WHERE uuid::text LIKE 'e2e00000-0000-4000-a000-0000000002__');

INSERT INTO authz.usr_role_org_map (usr, role, org_unit)
SELECT u.id, a.role, ou.id
  FROM (VALUES
        ('e2e00000-0000-4000-a000-000000000201', 'incident-coordinator', 'OLS'),
        ('e2e00000-0000-4000-a000-000000000201', 'incident-manager', 'OLS'),
        ('e2e00000-0000-4000-a000-000000000201', 'incident-staff', 'OLS'),
        ('e2e00000-0000-4000-a000-000000000202', 'incident-manager', 'MAIN'),
        ('e2e00000-0000-4000-a000-000000000202', 'incident-staff', 'OLS'),
        ('e2e00000-0000-4000-a000-000000000203', 'incident-admin', 'OLS'),
        ('e2e00000-0000-4000-a000-000000000204', 'incident-staff', 'OLS'),
        ('e2e00000-0000-4000-a000-000000000205', 'incident-data', 'OLS')
       ) AS a (usr_uuid, role, unit_code)
  JOIN auth.usr u ON u.uuid = a.usr_uuid::uuid
  JOIN org.unit ou ON ou.code = a.unit_code AND ou.deleted_at IS NULL;

COMMIT;

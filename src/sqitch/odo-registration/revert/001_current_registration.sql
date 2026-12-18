-- Revert current-odo:001_current_registration from pg
--
-- Deliberately removes nothing. The deploy inserted only what was
-- missing, and nothing records which rows those were: on most databases
-- odo-register installed them all first. Deleting Current's roles,
-- grants and templates here would take them from every user and
-- notification that depends on them, which is a decision to make on
-- purpose (odo-admin), not a side effect of a revert.

BEGIN;

COMMIT;

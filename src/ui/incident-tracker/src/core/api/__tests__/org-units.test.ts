import { describe, it, expect } from 'vitest';
import { isLibraryServicePoint, type OrgUnitType } from '../org-units';

const type = (fields: Partial<OrgUnitType>): OrgUnitType => ({ id: 1, label: 'T', parent: null, ...fields });

describe('isLibraryServicePoint', () => {
  it('is a library-run building, mobile or online service', () => {
    for (const presence of ['building', 'mobile', 'online'] as const) {
      expect(isLibraryServicePoint(type({ presence, operator: 'library' }))).toBe(true);
      expect(isLibraryServicePoint(type({ presence, operator: 'partner' }))).toBe(false);
    }
  });

  it('is never a device or a grouping', () => {
    for (const presence of ['device', 'grouping'] as const) {
      expect(isLibraryServicePoint(type({ presence, operator: 'library' }))).toBe(false);
    }
  });

  it("follows the type's fields over the older flag", () => {
    expect(isLibraryServicePoint(type({ presence: 'grouping', operator: 'library', can_have_staff: true }))).toBe(false);
  });

  it('falls back to can_have_staff from an odo older than presence and operator', () => {
    expect(isLibraryServicePoint(type({ can_have_staff: true }))).toBe(true);
    expect(isLibraryServicePoint(type({ can_have_staff: false }))).toBe(false);
    expect(isLibraryServicePoint(type({}))).toBe(false);
  });

  it('is false without a type', () => {
    expect(isLibraryServicePoint(undefined)).toBe(false);
  });
});

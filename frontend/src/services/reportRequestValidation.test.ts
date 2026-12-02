import { describe, expect, it } from 'vitest';
import fixture from '../../../tests/fixtures/report-request-contract.json';
import { validateReportRequest } from './reportRequestValidation';

describe('Report request contract shared with Rust', () => {
  it.each(fixture.cases)('$name', ({ patch, valid }) => {
    expect(validateReportRequest({ ...fixture.request, ...patch })).toBe(valid);
  });
});

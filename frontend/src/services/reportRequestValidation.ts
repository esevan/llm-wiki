// A UI preflight; the native request parser remains authoritative.
function record(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}
function only(value: Record<string, unknown>, fields: string) {
  return Object.keys(value).every(key => fields.split(' ').includes(key));
}
function text(value: unknown, max: number, blank = false): value is string {
  return typeof value === 'string' && (blank || value.trim().length > 0) && [...value].length <= max;
}
function date(value: unknown): value is string {
  if (typeof value !== 'string' || !/^\d{4}-\d\d-\d\d$/.test(value)) return false;
  const iso = new Date(value + 'T00:00:00Z');
  return Number.isFinite(+iso) && iso.toISOString().slice(0, 10) === value;
}

export function validateReportRequest(value: unknown): boolean {
  if (!record(value) || !only(value, 'operationId audience tone locale periodMode startDate endDate blocks')
    || typeof value.operationId !== 'string' || !/^[\da-f]{8}(?:-[\da-f]{4}){3}-[\da-f]{12}$/i.test(value.operationId)
    || !text(value.audience, 160) || !text(value.tone, 1000)
    || (value.locale !== 'ko' && value.locale !== 'en')
    || (value.periodMode !== undefined && value.periodMode !== 'week'
      && value.periodMode !== 'month' && value.periodMode !== 'custom')
    || !date(value.startDate) || !date(value.endDate) || value.startDate > value.endDate
    || !Array.isArray(value.blocks) || value.blocks.length > 30) return false;
  const ids = new Set<string>();
  const tasks = new Set<string>();
  const scope: string[] = [];
  let toc = false;
  for (const block of value.blocks) {
    if (!record(block) || !text(block.id, 80) || !/^[A-Za-z0-9_-]+$/.test(block.id) || ids.has(block.id)) return false;
    ids.add(block.id);
    if (block.type === 'task') {
      if (!only(block, 'type id taskId intent emphasis') || !text(block.taskId, 160)
        || tasks.has(block.taskId) || !text(block.emphasis, 2000, true)
        || (block.intent !== 'report' && block.intent !== 'decision')) return false;
      tasks.add(block.taskId);
      continue;
    }
    if (!text(block.title, 160) || /[\r\n]/.test(block.title)) return false;
    if (block.type === 'toc') {
      if (toc || !only(block, 'type id title instruction')
        || (block.instruction !== null && block.instruction !== undefined && !text(block.instruction, 1000))) return false;
      toc = true;
    } else if (block.type === 'extra') {
      if (!only(block, 'type id title instruction taskIds') || !text(block.instruction, 2000)) return false;
      if (block.taskIds !== null && block.taskIds !== undefined) {
        if (!Array.isArray(block.taskIds) || !block.taskIds.every(id => typeof id === 'string')) return false;
        for (const id of block.taskIds) scope.push(id);
      }
    } else return false;
  }
  return tasks.size >= 1 && tasks.size <= 12 && scope.every(id => tasks.has(id));
}

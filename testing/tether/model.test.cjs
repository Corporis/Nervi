const { test } = require('node:test');
const assert = require('node:assert/strict');
const model = require('../../surfaces/tether/web/model.js');
const frame = require('../../fixtures/hub-frame.json');

function memoryStorage(value = null, name = 'panel.group') {
  return {
    async get(key) { assert.equal(key, name); return value; },
    async set(key, next) { assert.equal(key, name); value = next; },
    value() { return value; },
  };
}
const notificationStorage = value => memoryStorage(value, 'notifications.settings');
const settled = () => new Promise(setImmediate);
const hubPreferences = settings => model.notificationPreferences(settings, true, 0);
test('grouping survives closing and reopening the panel', async () => {
  const storage = memoryStorage();
  const first = model.groupingPreference(storage);
  await first.load();
  assert.equal(first.mode('priority'), 'priority');
  await first.select('machine', 'priority');
  const reopened = model.groupingPreference(storage);
  await reopened.load();
  assert.equal(reopened.mode('priority'), 'machine');
});
test('a companion grouping change supersedes the saved panel choice', async () => {
  const storage = memoryStorage(JSON.stringify({mode:'machine', settingsGroup:'priority'}));
  const grouping = model.groupingPreference(storage);
  await grouping.load();
  assert.equal(grouping.mode('priority'), 'machine');
  assert.equal(grouping.mode('status'), 'status');
  await new Promise(setImmediate);
  const reopened = model.groupingPreference(storage);
  await reopened.load();
  assert.equal(reopened.mode('status'), 'status');
  // The old local override must not return if companion settings change again.
  assert.equal(reopened.mode('priority'), 'priority');
});
test('unknown companion settings do not discard a saved grouping', async () => {
  const storage = memoryStorage(JSON.stringify({mode:'machine', settingsGroup:'status'}));
  const grouping = model.groupingPreference(storage);
  await grouping.load();
  assert.equal(grouping.mode(undefined), 'machine');
  assert.equal(grouping.mode('status'), 'machine');
  assert.deepEqual(JSON.parse(storage.value()), {mode:'machine', settingsGroup:'status'});
});
test('a grouping chosen before settings load adopts the first known settings', async () => {
  const storage = memoryStorage();
  const grouping = model.groupingPreference(storage);
  await grouping.select('status');
  assert.equal(grouping.mode('machine'), 'status');
  await new Promise(setImmediate);
  assert.deepEqual(JSON.parse(storage.value()), {mode:'status', settingsGroup:'machine'});
  assert.equal(grouping.mode('priority'), 'priority');
});
test('a late storage read cannot overwrite a new user choice', async () => {
  let resolve;
  const storage = memoryStorage();
  storage.get = () => new Promise(done => { resolve = done; });
  const grouping = model.groupingPreference(storage);
  const loading = grouping.load();
  await grouping.select('machine', 'priority');
  resolve(JSON.stringify({mode:'status', settingsGroup:'priority'}));
  await loading;
  assert.equal(grouping.mode('priority'), 'machine');
});
test('invalid stored grouping falls back to companion settings', async () => {
  for (const value of ['bad json', 'null', '[]', '{"mode":"unknown","settingsGroup":"priority"}',
    '{"mode":"machine","settingsGroup":"unknown"}', '{"mode":"machine"}']) {
    const grouping = model.groupingPreference(memoryStorage(value));
    await grouping.load();
    assert.equal(grouping.mode('status'), 'status');
  }
  const grouping = model.groupingPreference(memoryStorage());
  await assert.rejects(grouping.select('unknown', 'priority'), /Invalid/);
});
test('rapid grouping writes stay ordered and recover after a failed write', async () => {
  let finishFirst;
  const written = [];
  const grouping = model.groupingPreference({
    set(key, value) {
      written.push(JSON.parse(value).mode);
      if (written.length === 1) return new Promise((_, fail) => { finishFirst = fail; });
    },
  });
  const first = grouping.select('machine', 'priority');
  const firstFailure = assert.rejects(first, /unavailable/);
  const second = grouping.select('status', 'priority');
  await new Promise(setImmediate);
  assert.deepEqual(written, ['machine']);
  finishFirst(new Error('unavailable'));
  await firstFailure;
  await second;
  assert.deepEqual(written, ['machine', 'status']);
  assert.equal(grouping.mode('priority'), 'status');
});
test('notification commands are for this instance and are not repeated', () => {
  const seen = new Set();
  const frame = { notifications: [
    { id: 'n1', target: 'tether', title: 'Approval needed', body: 'return\nnow', jobId: 'job-1', sound: true },
    { id: 'n2', target: 'macos', title: 'Other', body: '' },
    { id: '', target: 'tether', title: 'nope', body: '' },
    { id: 'n1', target: 'tether', title: 'Approval needed', body: 'return' },
  ]};
  assert.deepEqual(model.takeNotifications(frame, 'tether', seen), [
    { id: 'n1', title: 'Approval needed', body: 'return now', jobId: 'job-1', sound: true }
  ]);
  assert.deepEqual(model.takeNotifications(frame, 'tether', seen), []);
  const note = model.takeNotifications({ notifications: [{ id: 'n3', target: 'tether', title: '  ', body: 'x'.repeat(300) }] }, 'tether', seen)[0];
  assert.equal(note.title, 'Nerve');
  assert.equal(note.body.length, 240);
});
test('reads authoritative projection, order and summary', () => {
  const rows=model.jobs(frame);
  assert.deepEqual(rows.map(j=>j.id),frame.jobs.map(j=>j.id));
  for(const row of rows) assert.equal(model.classify({...row,lifecycle:'ended',outcome:'failure'}),row.display.status);
  assert.match(model.status(rows,true,frame.summary).label,new RegExp(`${frame.summary.total} jobs`));
  assert.deepEqual(model.status(rows,false,frame.summary).segments,[]);
});
test('the ribbon follows hub-selected jobs and the macOS default size curve', () => {
  const job = (status, paintsRibbon = true) => ({ display: { status, paintsRibbon } });
  const rows = [job('running'), job('running'), job('problem', false), job('success'), job('running')];
  const item = model.status(rows, true, { total: 4 });
  assert.deepEqual(item.segments.map(segment => segment.color), [0x0A84FF, 0x30D158, 0x0A84FF]);
  assert.equal(item.segments[0].weight, item.segments[2].weight * 2);
  assert.deepEqual(item.ribbon, { width: 103, thickness: 7, motion: 'transitionsOnly', idleColor: 0x8e8e93 });
  assert.equal(model.status([], true, { total: 0 }).ribbon.width, 31);
  assert.equal(model.status(rows, true, { total: 40 }).ribbon.width, 116);
  assert.ok(model.isStatusPhrase('Turn complete'));
  assert.ok(!model.isStatusPhrase('Finished Bash'));
});
test('macOS preferences set ribbon size, palette, idle visibility and motion', () => {
  const prefs = model.preferences({ ribbonLengthScale: 1, ribbonThickness: 5,
    hideWhenIdle: true, ribbonMotionStyle: 'statusPulse',
    statusColors: { running: {r: 0, g: 1, b: .5}, inactive: {r: 0, g: 0, b: 0} } });
  const job = { display: { status: 'running', paintsRibbon: true } };
  const item = model.status([job], true, { total: 1 }, prefs);
  assert.deepEqual(item.ribbon, { width: 37, thickness: 5, motion: 'statusPulse', idleColor: 0 });
  assert.equal(item.segments[0].color, 0x00ff80);
  assert.equal(model.status([job], true, { total: 1 }, prefs, true).ribbon.motion, 'none');
  assert.equal(model.status([], true, { total: 0 }, prefs).hidden, true);
  assert.equal(model.status([], false, { total: 0 }, prefs).hidden, false);
});
test('notification preferences preserve OS eligibility and pass DND and mute settings to Hub', () => {
  const settings = { dndEnabled: true, dndStartMinutes: 1260, dndEndMinutes: 420,
    mutedSourceIds: ['codex'], mutedProjectIds: ['/tmp/project'], notificationSoundEnabled: false };
  const result = model.notificationPreferences(settings, true, 60);
  assert.equal(result.enabled, true);
  assert.equal(result.sound, false);
  assert.deepEqual([result.dndEnabled, result.dndStart, result.dndEnd, result.utcOffsetMinutes], [true, 1260, 420, 60]);
  assert.deepEqual([result.mutedSources, result.mutedProjects], [['codex'], ['/tmp/project']]);
  assert.equal(model.notificationPreferences(settings, false, 60).enabled, false);
  assert.equal(model.notificationPreferences({...settings, notificationsPaused: true}, true, 60).enabled, false);
});
test('a restarted page without a settings snapshot keeps the remembered notification preferences', async () => {
  const storage = notificationStorage();
  const first = model.notificationMemory(storage);
  await first.load();
  const real = { notificationsPaused: true, notificationSoundEnabled: false, dndEnabled: true,
    dndStartMinutes: 1260, mutedSourceIds: ['codex'], mutedProjectIds: ['/tmp/project'], ribbonThickness: 5 };
  assert.equal(first.settings(real, true), real);
  await settled();
  // Only the notification fields are stored.
  assert.deepEqual(JSON.parse(storage.value()), { notificationsPaused: true, notificationSoundEnabled: false,
    dndEnabled: true, dndStartMinutes: 1260, mutedSourceIds: ['codex'], mutedProjectIds: ['/tmp/project'] });
  const restarted = model.notificationMemory(storage);
  await restarted.load();
  assert.deepEqual(hubPreferences(restarted.settings({}, false)), hubPreferences(real));
  assert.equal(hubPreferences(restarted.settings({}, false)).enabled, false);
});
test('nothing remembered and no settings snapshot configures default notification preferences', async () => {
  for (const storage of [notificationStorage(), undefined, {}]) {
    const memory = model.notificationMemory(storage);
    await memory.load().catch(() => {});
    assert.deepEqual(hubPreferences(memory.settings({}, false)), hubPreferences({}));
  }
  assert.equal(hubPreferences({}).enabled, true);
});
test('a real settings snapshot overrides the remembered notification preferences and replaces them', async () => {
  const storage = notificationStorage(JSON.stringify({ notificationsPaused: true, mutedSourceIds: ['codex'] }));
  const memory = model.notificationMemory(storage);
  await memory.load();
  const real = { notifyFailure: false, longTaskSuccessThresholdSeconds: null };
  assert.equal(memory.settings(real, true), real);
  await settled();
  assert.deepEqual(JSON.parse(storage.value()), { notifyFailure: false });
  const restarted = model.notificationMemory(storage);
  await restarted.load();
  assert.deepEqual(restarted.settings({}, false), { notifyFailure: false });
});
test('an unchanged settings snapshot is written once', async () => {
  let writes = 0;
  const storage = notificationStorage();
  const set = storage.set;
  storage.set = (key, value) => { writes++; return set(key, value); };
  const memory = model.notificationMemory(storage);
  await memory.load();
  for (let turn = 0; turn < 3; turn++) { memory.settings({ notificationsPaused: true }, true); await settled(); }
  assert.equal(writes, 1);
});
test('malformed remembered notification preferences are ignored', async () => {
  for (const value of ['bad json', 'null', '[]', '"paused"', '7', '{"notificationsPaused":"yes"}',
    '{"mutedSourceIds":"codex"}', '{"mutedProjectIds":[1]}', '{"dndStartMinutes":"late"}',
    '{"notificationsPaused":true,"dndEnabled":1}']) {
    const memory = model.notificationMemory(notificationStorage(value));
    await memory.load();
    assert.deepEqual(memory.settings({}, false), {}, value);
  }
  // Fields the plugin does not own never come back out of storage.
  const memory = model.notificationMemory(notificationStorage('{"notificationsPaused":true,"ribbonThickness":9}'));
  await memory.load();
  assert.deepEqual(memory.settings({}, false), { notificationsPaused: true });
});
test('a late storage read cannot overwrite newer real notification settings', async () => {
  let resolve;
  const storage = notificationStorage();
  storage.get = () => new Promise(done => { resolve = done; });
  const memory = model.notificationMemory(storage);
  const loading = memory.load();
  memory.settings({ notificationsPaused: true }, true);
  resolve(JSON.stringify({ notificationsPaused: false, mutedSourceIds: ['stale'] }));
  await loading;
  assert.deepEqual(memory.settings({}, false), { notificationsPaused: true });
  await settled();
  assert.deepEqual(JSON.parse(storage.value()), { notificationsPaused: true });
});
test('a failed notification settings write does not break later writes, and is tried again', async () => {
  const written = [];
  let failures = 1;
  const memory = model.notificationMemory({
    async get() { throw new Error('unavailable'); },
    async set(key, value) {
      if (failures-- > 0) throw new Error('unavailable');
      written.push(JSON.parse(value));
    },
  });
  await assert.rejects(memory.load(), /unavailable/);
  assert.deepEqual(memory.settings({}, false), {});
  const paused = { notificationsPaused: true };
  assert.equal(memory.settings(paused, true), paused);
  await settled();
  assert.deepEqual(written, []);
  memory.settings(paused, true);
  await settled();
  memory.settings({ notificationsPaused: false }, true);
  await settled();
  assert.deepEqual(written, [{ notificationsPaused: true }, { notificationsPaused: false }]);
});
test('remembered notification preferences fit the host limit for one stored value', async () => {
  const storage = notificationStorage();
  const memory = model.notificationMemory(storage);
  await memory.load();
  const real = { notificationsPaused: true, dndEnabled: true,
    mutedProjectIds: Array.from({ length: 2000 }, (_, index) => '/项目/' + String(index).padStart(40, '0')) };
  memory.settings(real, true);
  await settled();
  assert.ok(Buffer.byteLength(storage.value()) <= 64 * 1024);
  assert.deepEqual(JSON.parse(storage.value()), { notificationsPaused: true, dndEnabled: true });
});
test('a matching member retains its group and panel counts still come from the Hub', () => {
  const job = (id, role, status, extra = {}) => ({ id, name: id, status,
    display: { role, status, section: 'active', machineGroup: 'local', ...extra } });
  const parent = job('parent', 'group', 'running');
  const member = job('member', 'member', 'attention', { groupId: 'parent' });
  const remote = job('remote', 'job', 'running', { machineGroup: 'remote', sourceOnline: false });
  const jobs = [parent, member, remote];
  const list = model.taskTree(jobs, [member], [], 'priority', false, 'attention');
  assert.deepEqual(list.groups[0].jobs, [parent]);
  assert.deepEqual(list.children.get(parent.id), [member]);
  assert.deepEqual(model.tallies({ counts: { running: 2, attention: 1 } }), { running: 2, attention: 1 });
  const all = model.taskTree(jobs, jobs, [], 'priority', false, 'never');
  assert.deepEqual(all.groups[0].jobs, [parent, remote]);
  assert.deepEqual(all.children, new Map());
});
test('rejects an old protocol instead of managing jobs locally', () => {
  assert.throws(()=>model.jobs({jobs:[]}),/Upgrade/);
});
test('rejects malformed snapshots instead of replacing valid state with an empty list', () => {
  for (const patch of [{jobs:null},{jobs:[null]},{jobs:[{id:'bad'}]},
    {jobs:[{id:'bad',display:{status:'unknown'}}]}, {revision:NaN}, {revision:-1}, {hubInstanceId:null},
    {machines:[null]}, {jobs:[frame.jobs[0],frame.jobs[0]]},
    {jobs:[{...frame.jobs[0],timeline:[null]}]}]) {
    assert.throws(()=>model.jobs({...frame,...patch}),/Invalid/);
  }
});
test('a click target keeps the terminal, workspace and prompt the hub already named', () => {
  const job = {
    extensions: { terminal: { host: 'studio', terminal: '/dev/ttys001' }, lastPrompt: 'ship it' },
    context: { workspace: '/tmp/nerve' }, location: { openURL: 'file:///tmp/nerve' }
  };
  assert.deepEqual(model.jump(job), {
    target: { host: 'studio', terminal: '/dev/ttys001' },
    directory: '/tmp/nerve', url: 'file:///tmp/nerve', prompt: 'ship it'
  });
  assert.equal(model.jump({}).target, null);
  assert.equal(model.jump({}).directory, '');
});
test('tab marks translate hub-selected states without classifying or deduplicating jobs', () => {
  const target = {host:'studio',terminal:'/dev/ttys001'};
  assert.deepEqual(model.tabIndicators({tabIndicators:[{target,status:'attention',label:'Needs you'}]}),
    [{target,color:model.colors[1],label:'Needs you'}]);
  assert.deepEqual(model.tabIndicators({}),[]);
  assert.deepEqual(model.tabIndicators({tabIndicators:[{target,status:'unknown'}]}),[]);
});
test('a failed storage read is retried by the next load', async () => {
  const storage = memoryStorage(JSON.stringify({mode:'machine', settingsGroup:'priority'}));
  const read = storage.get;
  let reads = 0;
  storage.get = key => (++reads === 1 ? Promise.reject(new Error('unavailable')) : read(key));
  const grouping = model.groupingPreference(storage);
  await assert.rejects(grouping.load(), /unavailable/);
  await grouping.load();
  assert.equal(reads, 2);
  assert.equal(grouping.mode('priority'), 'machine');
});
test('a grouping write made by mode reports its failure like select does', async () => {
  const failures = [];
  const storage = memoryStorage(JSON.stringify({mode:'machine', settingsGroup:'priority'}));
  storage.set = async () => { throw new Error('disk full'); };
  const grouping = model.groupingPreference(storage, error => failures.push(error.message));
  await grouping.load();
  assert.equal(grouping.mode('status'), 'status');
  await settled();
  assert.deepEqual(failures, ['disk full']);
  await assert.rejects(grouping.select('machine', 'status'), /disk full/);
});
test('a problem the host should know about is said beside the counts', () => {
  const rows = model.jobs(frame);
  const quiet = model.status(rows, true, frame.summary);
  const problem = model.status(rows, true, frame.summary, model.preferences(), false, 'Notification settings not sent to Nerve hub');
  assert.equal(problem.label, quiet.label + ' · Notification settings not sent to Nerve hub');
  assert.equal(model.status(rows, false, frame.summary, model.preferences(), false, 'x').label, 'Nerve · Disconnected · x');
});

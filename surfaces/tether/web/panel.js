'use strict';
(() => {
  const model = globalThis.NerveModel;
  const bridge = globalThis.tether;
  const background = bridge?.background;
  const popup = bridge?.panelPopup;
  const grouping = model.groupingPreference(bridge?.storage, groupingNotSaved);
  const notificationMemory = model.notificationMemory(bridge?.storage);
  // Storage that never answers must not hold back notification settings.
  const memoryLoadLimit = 2000;
  const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)');
  const baseURL = 'http://127.0.0.1:17890';
  const endpoint = baseURL + '/v1/stream?surface=tether';
  const deliveredNotes = new Set();
  let instance, revision = -1, stream;
  let summary = {}, current = [], machines = [], filter = 'all', phase = 'connecting';
  let frame, preferences = model.preferences(), rawSettings = {}, settingsSignature;
  let authorized = false, permissionRequested = false, configured, settingsTimer, sharedPanel = false;
  let notificationUpgradeBlocked = false;
  // Why the Hub does not have this plugin's notification settings, if it does not.
  const settingsNotSent = 'Notification settings not sent to Nerve hub';
  let settingsProblem = '';
  let selectedJob, activation, activationOpened = false, settingsKnown = false;
  let published, lastEnsure = -Infinity;
  let disposed = false, pending = false, retry = null, delay = 1000;
  const lastReport = new Map();
  const rows = new Map(), headings = new Map(), blanks = new Map();
  const container = document.getElementById('jobs');
  const empty = document.getElementById('empty');
  const connection = document.getElementById('connection');
  const runningCount = document.getElementById('running-count');
  const attentionChip = document.getElementById('attention');
  const attentionCount = document.getElementById('attention-count');
  const retryButton = document.getElementById('retry');
  const note = document.getElementById('note');
  const noteLabel = document.getElementById('note-label');
  const searchBox = document.getElementById('search-box');
  const search = document.getElementById('search');
  const refreshButton = document.getElementById('refresh');
  const clearButton = document.getElementById('clear');
  const settingsButton = document.getElementById('settings');
  const groupControl = document.querySelector('.group');
  const groupSelect = document.getElementById('group');
  let groupMode = 'priority';
  const phases = {
    connecting: ['waiting', 'Connecting to Nerve hub'],
    live: ['success', 'Connected'],
    offline: ['problem', 'Hub unavailable · last snapshot retained · retry or run nerve-hub ensure'],
    denied: ['attention', 'Network access denied · allow Nerve in Tether Settings → Extensions, then retry'],
    upgrade: ['attention', 'Upgrade Nerve hub · protocol version 2 required · retry after upgrading'],
    invalid: ['problem', 'Invalid hub snapshot · last valid snapshot retained · retry to reconnect'],
    unavailable: ['inactive', 'Open this plugin in Tether to connect to Nerve hub']
  };
  const timeFormat = new Intl.DateTimeFormat(undefined, { hour: '2-digit', minute: '2-digit' });
  const columnWidths = { name: 'clamp(62px, 27vw, 108px)', summary: 'minmax(0, 1fr)',
    machine: 'clamp(44px, 16vw, 72px)', updated: 'clamp(44px, 16vw, 72px)' };
  if (background) document.body.hidden = true;
  function applyGrouping() {
    groupMode = grouping.mode(settingsKnown ? preferences.group : undefined);
    groupSelect.value = groupMode;
    applyGroupLabel();
  }
  function applySettings(raw, known = true) {
    // Once real settings have been seen, an unknown snapshot keeps the last known.
    if (!known && settingsKnown) return;
    const becameKnown = known && !settingsKnown;
    settingsKnown ||= known;
    const next = JSON.stringify(raw);
    if (settingsSignature === next && !becameKnown) return;
    settingsSignature = next;
    rawSettings = raw;
    preferences = model.preferences(raw);
    model.order.forEach((status, index) => document.documentElement.style.setProperty(
      '--' + status, '#' + preferences.palette[index].toString(16).padStart(6, '0')));
    applyGrouping();
  }

  function element(tag, className, text = '') {
    const node = document.createElement(tag);
    node.className = className;
    node.textContent = text;
    return node;
  }
  function circle(status) {
    const dot = element('span', 'dot');
    dot.dataset.status = status;
    dot.setAttribute('aria-hidden', 'true');
    return dot;
  }
  function timestamp(value) {
    if (!value) return null;
    const date = new Date(value);
    if (!Number.isFinite(date.getTime())) return null;
    const node = element('time', '', timeFormat.format(date));
    node.dateTime = date.toISOString();
    node.title = date.toLocaleString();
    return node;
  }
  // Same clock the macOS row uses: endedAt, else startedAt, else updatedAt.
  // Abbreviated like the panel ("41 min ago"), not a clock time.
  function rowInstant(job) {
    if (job.lifecycle === 'ended' && job.endedAt) return job.endedAt;
    return job.startedAt || job.updatedAt || '';
  }
  function relativePhrase(value) {
    const date = new Date(value);
    const ms = date.getTime();
    if (!Number.isFinite(ms)) return '';
    const seconds = Math.round((Date.now() - ms) / 1000);
    const abs = Math.abs(seconds);
    const unit = abs < 45 ? [abs, 'sec']
      : abs < 3600 ? [Math.round(abs / 60), 'min']
      : abs < 86400 ? [Math.round(abs / 3600), 'hr']
      : abs < 86400 * 7 ? [Math.round(abs / 86400), 'day']
      : [Math.round(abs / (86400 * 7)), 'wk'];
    return seconds < 0 ? `in ${unit[0]} ${unit[1]}` : `${unit[0]} ${unit[1]} ago`;
  }
  function chevron() {
    const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    svg.setAttribute('viewBox', '0 0 16 16');
    svg.setAttribute('aria-hidden', 'true');
    const path = document.createElementNS('http://www.w3.org/2000/svg', 'path');
    path.setAttribute('d', 'M6 3.5 11 8 6 12.5');
    svg.append(path);
    return svg;
  }
  function openJob(job) {
    if (!bridge) return;
    const place = model.jump(job);
    const payload = {};
    if (place.target) payload.target = place.target;
    if (place.directory) payload.directory = place.directory;
    if (place.url) payload.url = place.url;
    if (!payload.target && !payload.directory && !payload.url) return;
    bridge.call('host.focus', payload).catch(() => {});
  }
  function renderRow(job, offline) {
    let row = rows.get(job.id);
    if (!row) {
      row = element('div', 'row');
      row.dataset.jobId = job.id;
      const jump = element('button', 'jump');
      jump.type = 'button';
      const when = element('time', 'when');
      jump.append(circle('inactive'), element('span', 'name'), element('span', 'activity'),
        element('span', 'job-machine'), when, element('span', 'state'));
      jump.addEventListener('click', () => { if (row.job) openJob(row.job); });
      const more = element('details', 'more');
      const disclosure = element('summary', 'chevron');
      disclosure.setAttribute('aria-label', 'Details');
      disclosure.append(chevron());
      more.append(disclosure, element('div', 'row-content'));
      more.addEventListener('toggle', () => { if (row.hasMembers) render(); });
      row.append(jump, more);
      rows.set(job.id, row);
    }
    row.job = job;
    row.classList.toggle('offline', offline);
    const jump = row.firstElementChild;
    const label = [job.name || job.id, job.display.statusLabel,
      job.display.machineLabel, offline ? 'Machine offline · last snapshot' : '',
      phase !== 'live' ? phases[phase][1] : '', 'Open session'].filter(Boolean).join(' · ');
    jump.title = label;
    jump.setAttribute('aria-label', label);
    jump.dataset.status = job.status;
    jump.querySelector('.dot').dataset.status = job.status;
    jump.style.gridTemplateColumns = ['24px', ...preferences.columns.map(column => columnWidths[column])].join(' ');
    const name = jump.querySelector('.name');
    name.hidden = !preferences.columns.includes('name');
    name.textContent = job.name || job.id;
    const activity = model.activity(job);
    const activityCell = jump.querySelector('.activity');
    activityCell.hidden = !preferences.columns.includes('summary');
    activityCell.textContent = model.isStatusPhrase(activity) ? '' : activity;
    const machine = jump.querySelector('.job-machine');
    machine.hidden = !preferences.columns.includes('machine');
    machine.textContent = job.display.machineLabel || '';
    const when = jump.querySelector('.when');
    when.hidden = !preferences.columns.includes('updated');
    const instant = rowInstant(job);
    const parsed = instant ? new Date(instant) : null;
    if (parsed && Number.isFinite(parsed.getTime())) {
      when.dateTime = parsed.toISOString();
      when.title = parsed.toLocaleString();
      when.textContent = relativePhrase(instant);
    } else {
      when.removeAttribute('datetime');
      when.title = '';
      when.textContent = '';
    }
    jump.querySelector('.state').textContent = job.display.statusLabel || '';
    // Keep the disclosure and a focused jump alive across snapshots.
    const content = row.lastElementChild.lastElementChild;
    row.classList.toggle('member', job.display.role === 'member');
    row.classList.toggle('selected', job.id === selectedJob);
    const detailKey = JSON.stringify([job.name, model.activity(job), job.current, job.attention,
      job.producer, job.location, job.updatedAt, job.timeline, job.actions]);
    if (row.detailKey !== detailKey) {
      row.detailKey = detailKey;
      const nodes = [];
      if (model.activity(job)) nodes.push(element('p', 'activity', model.activity(job)));
      const context = job.producer?.name || job.producer?.id;
      if (context) nodes.push(element('p', 'context', context));
      for (const value of new Set([job.location?.focusHint, job.location?.logPath, job.location?.openURL].filter(Boolean))) {
        nodes.push(element('p', 'location', value));
      }
      if (job.updatedAt) {
        const time = timestamp(job.updatedAt);
        if (time) { time.title = 'Updated · ' + time.title; nodes.push(time); }
      }
      const actions = element('div', 'actions');
      for (const action of job.actions || []) {
        if (action.state !== 'available' || action.destructive || action.confirmationRequired) continue;
        const kind = action.kind?.toLowerCase();
        let perform;
        if (['copy', 'copy_summary', 'copysummary'].includes(kind)) {
          const title = job.name || job.id;
          const detail = job.current?.summary ?? job.current?.name ?? job.attention?.title;
          perform = () => bridge.call('host.copyText', { text: detail ? `${title} — ${detail}` : title });
        } else if (['open_logs', 'openlogs'].includes(kind) && job.location?.logPath
          && job.display.machineGroup === frame?.machineId) {
          perform = () => bridge.call('host.revealFile', { path: job.location.logPath });
        }
        if (!perform) continue;
        const button = element('button', 'job-action', action.title);
        button.type = 'button';
        button.addEventListener('click', () => perform().catch(() => { button.title = 'Action unavailable'; }));
        actions.append(button);
      }
      if (actions.childElementCount) nodes.push(actions);
      if (Array.isArray(job.timeline) && job.timeline.length) {
        const timeline = element('ol', 'timeline');
        timeline.setAttribute('aria-label', 'Task timeline');
        for (const entry of job.timeline) {
          const item = element('li', '');
          const time = timestamp(entry.timestamp);
          if (time) item.append(time);
          item.append(element('span', '', entry.title || entry.kind || ''));
          timeline.append(item);
        }
        nodes.push(timeline);
      }
      content.replaceChildren(...nodes);
    }
    row.lastElementChild.hidden = content.childElementCount === 0;
    return row;
  }
  function render() {
    if (background) return;
    document.body.dataset.connection = phase;
    const [status, label] = phases[phase];
    connection.dataset.status = phase === 'live' ? 'running' : status;
    connection.title = label;
    connection.setAttribute('aria-label', label);
    const tallies = model.tallies(summary);
    const running = tallies.running;
    const attention = tallies.attention;
    runningCount.textContent = phase === 'live' ? String(running) : '—';
    attentionChip.hidden = !(phase === 'live' && attention > 0);
    attentionCount.textContent = String(attention);
    attentionChip.title = attention + ' need attention';
    const quiet = phase === 'live' || phase === 'connecting' || phase === 'unavailable';
    note.hidden = quiet;
    noteLabel.textContent = quiet ? '' : label;
    clearButton.disabled = current.length === 0;
    container.classList.toggle('stale', phase !== 'live');
    container.setAttribute('aria-label', phase === 'live' ? 'Agent jobs' : 'Agent jobs · last valid snapshot');
    const selected = model.select(current, filter, search.value);
    const { groups: grouped, children } = model.taskTree(
      current, selected, machines, groupMode, groupMode === 'machine' && filter === 'all' && !search.value.trim(),
      preferences.members, selectedJob
    );
    const groups = new Map(grouped.map(section => [section.id, section]));
    const active = document.activeElement;
    const focusedID = active?.closest('.row')?.dataset.jobId;
    const oldIndex = [...container.querySelectorAll('.jump')].indexOf(active);
    const nodes = [];
    for (const section of grouped) {
      const id = section.id;
      let heading = headings.get(id);
      if (!heading) { heading = element('div', 'machine'); headings.set(id, heading); }
      const machine = machines.find(value => value.machineId === id || value.id === id);
      heading.textContent = section.title || id;
      heading.title = machine ? [machine.host, machine.state, machine.error].filter(Boolean).join(' · ') : section.title;
      nodes.push(heading);
      if (section.jobs.length === 0) {
        let blank = blanks.get(id);
        if (!blank) { blank = element('p', 'group-empty', 'No jobs on this machine'); blanks.set(id, blank); }
        nodes.push(blank);
      }
      for (const job of section.jobs) {
        const row = renderRow(job, job.display.sourceOnline === false);
        const members = children.get(job.id) || [];
        row.hasMembers = members.length > 0;
        if (row.hasMembers) row.lastElementChild.hidden = false;
        nodes.push(row);
        if (row.lastElementChild.open || members.some(member => member.id === selectedJob) || search.value.trim()) {
          for (const member of members) nodes.push(renderRow(member, member.display.sourceOnline === false));
        }
      }
    }
    // Reconcile only changed positions so SSE refreshes do not steal focus.
    let cursor = container.firstElementChild;
    for (const node of nodes) {
      if (node === cursor) cursor = cursor.nextElementSibling;
      else container.insertBefore(node, cursor);
    }
    while (cursor) { const next = cursor.nextElementSibling; cursor.remove(); cursor = next; }
    for (const id of rows.keys()) if (!current.some(job => job.id === id)) rows.delete(id);
    for (const id of headings.keys()) if (!groups.has(id)) headings.delete(id);
    for (const id of blanks.keys()) if (!groups.has(id) || groups.get(id).jobs.length) blanks.delete(id);
    if (focusedID && !container.contains(document.activeElement)) {
      const toggles = [...container.querySelectorAll('.jump')];
      const target = rows.get(focusedID)?.isConnected ? rows.get(focusedID).firstElementChild
        : toggles[Math.min(Math.max(oldIndex, 0), toggles.length - 1)];
      if (target) target.focus({ preventScroll: true });
    }
    empty.hidden = nodes.length > 0;
    const message = phase !== 'live' ? label : model.listEmptyCopy(filter, search.value, current.length);
    empty.title = message;
    empty.querySelector('p').textContent = nodes.length ? '' : message;
    empty.querySelector('.dot').dataset.status = phase !== 'live' ? status : 'inactive';
  }
  function report() {
    if (!background) return;
    const status = model.status(current, phase === 'live', summary, preferences, reducedMotion.matches, settingsProblem);
    for (const [method, payload] of [
      ['host.status', status],
      ['host.tabIndicators', phase === 'live' ? model.tabIndicators(frame, preferences.palette) : []]
    ]) {
      const signature = JSON.stringify(payload);
      if (lastReport.get(method) === signature) continue;
      lastReport.set(method, signature);
      bridge.call(method, payload).catch(() => {
        if (lastReport.get(method) === signature) lastReport.delete(method);
      });
    }
  }
  function publishPanel() {
    if (!background) return;
    const signature = JSON.stringify([instance, revision, phase, settingsSignature, settingsKnown]);
    if (published === signature) return;
    published = signature;
    const snapshot = frame && { ...frame, notifications: [] };
    bridge.call('host.panelState', { phase, settings: rawSettings, settingsKnown, frame: snapshot }).catch(() => {
      if (published === signature) published = undefined;
    });
  }
  function showPhase(next) {
    phase = next; render(); report(); publishPanel();
  }
  // Before any real snapshot, the last remembered companion settings stand in for it.
  function notificationSettings() {
    return notificationMemory.settings(rawSettings, settingsKnown);
  }
  async function configureNotifications(force = false) {
    const settings = model.notificationPreferences(notificationSettings(), authorized, -new Date().getTimezoneOffset());
    const signature = JSON.stringify(settings);
    if (!force && configured === signature) return;
    await bridge.call('network.put', { url: baseURL + '/v1/clients/tether', body: settings });
    configured = signature;
  }
  async function readSettings() {
    const snapshot = await bridge.call('host.settingsSnapshot', {});
    const before = JSON.stringify([settingsSignature, settingsKnown]);
    if (snapshot !== null) applySettings(snapshot || {});
    if (JSON.stringify([settingsSignature, settingsKnown]) !== before) { report(); publishPanel(); }
  }
  async function refreshSettings() {
    if (disposed) return;
    try {
      if (await readHostState() && await sendNotificationSettings()) {
        await requestPermission();
        if (phase === 'live' && !notificationStream && !notificationUpgradeBlocked && authorized) connect();
      }
    } finally {
      if (!disposed) settingsTimer = setTimeout(refreshSettings, 2500);
    }
  }
  // Settings and OS permission; false while the host cannot answer yet.
  async function readHostState() {
    try {
      await readSettings();
      authorized = (await bridge.call('host.notificationPermission', {})).authorized;
      return true;
    } catch (_) {
      // A display connection is available while OS authorization or consent is pending.
      return false;
    }
  }
  // PUT /v1/clients/tether. A failure is said in the status label until a PUT succeeds.
  async function sendNotificationSettings() {
    let problem = '';
    try {
      await configureNotifications();
    } catch (error) {
      console.error('Nerve: could not send notification settings', error);
      problem = settingsNotSent;
    }
    if (problem !== settingsProblem) { settingsProblem = problem; report(); }
    return !problem;
  }
  async function requestPermission() {
    if (authorized || permissionRequested || !model.notificationPreferences(notificationSettings(), true, 0).enabled) return;
    permissionRequested = true;
    try {
      await bridge.call('host.requestNotifications', {});
    } catch (_) {
      // Consent pending or declined: the host reports the answer as notificationPermission.
    }
  }
  let notificationStream = false;
  function ensureHub() {
    if (!background || Date.now() - lastEnsure < 15000) return;
    lastEnsure = Date.now();
    bridge.call('host.ensureCompanion', {}).catch(() => {});
  }
  function reconnect() {
    if (disposed || retry) return;
    showPhase('offline');
    ensureHub();
    retry = setTimeout(() => { retry = null; connect(); }, delay);
    delay = Math.min(delay * 2, 15000);
  }
  async function connect() {
    if (disposed || pending || !bridge) return;
    pending = true;
    showPhase('connecting');
    try {
      if (stream) {
        const previous = stream; stream = null;
        await bridge.call('network.closeStream', { stream: previous }).catch(() => {});
      }
      if (disposed) return;
      notificationStream = false;
      if (background && authorized && !notificationUpgradeBlocked) {
        try { await configureNotifications(true); notificationStream = true; } catch (_) {}
      }
      let opened;
      if (notificationStream) {
        try {
          opened = await bridge.call('network.stream', { url: endpoint + '&instanceId=tether&notifications=true' });
        } catch (error) {
          if (error.message !== 'consentDenied' && error.message !== 'permissionDenied') throw error;
          notificationUpgradeBlocked = true;
          notificationStream = false;
        }
      }
      opened ??= await bridge.call('network.stream', { url: endpoint });
      if (disposed) { await bridge.call('network.closeStream', { stream: opened.stream }); return; }
      stream = opened.stream;
    } catch (error) {
      if (disposed) return;
      if (['permissionDenied', 'consentDenied', 'noSession'].includes(error.message)) {
        showPhase('denied');
      } else reconnect();
    } finally { pending = false; }
  }
  function acceptFrame(next) {
    const jobs = model.jobs(next);
    if (instance === next.hubInstanceId && next.revision < revision) return false;
    if (background && instance && instance !== next.hubInstanceId) {
      deliveredNotes.clear(); configured = undefined;
    }
    instance = next.hubInstanceId; revision = next.revision;
    current = jobs; summary = next.summary || {}; machines = next.machines || [];
    frame = next;
    return true;
  }
  function revealActivatedJob() {
    if (!activation || activationOpened) return;
    const row = rows.get(activation);
    if (!row?.isConnected) return;
    activationOpened = true;
    row.lastElementChild.open = true;
    row.scrollIntoView({ block: 'nearest' });
    row.firstElementChild.focus({ preventScroll: true });
    openJob(row.job);
  }
  async function readPanelState() {
    const state = await bridge.call('host.panelState', {});
    if (disposed || !state) return;
    applySettings(state.settings || {}, state.settingsKnown === true);
    if (state.frame) acceptFrame(state.frame);
    phase = state.phase;
    render(); revealActivatedJob();
  }
  function reportNotification(id, delivered) {
    postHub('/v1/notifications/result', { id, delivered }).catch(() => {});
  }
  if (bridge) bridge.onEvent = event => {
    if (disposed) return;
    switch (event.type) {
      case 'notificationPermission':
        authorized = event.authorized;
        if (authorized && !notificationStream && !notificationUpgradeBlocked) connect();
        return;
      case 'notificationResult':
        reportNotification(event.id, event.delivered); return;
      case 'notificationActivation':
        selectedJob = activation = event.token;
        activationOpened = false;
        filter = 'all'; search.value = '';
        render(); revealActivatedJob(); return;
      case 'panelState': readPanelState().catch(() => {}); return;
      case 'retryPanel':
        if (background) {
          clearTimeout(retry); retry = null; delay = 1000;
          notificationUpgradeBlocked = false;
          ensureHub(); connect();
        }
        return;
      case 'data': case 'end': case 'error': break;
      default: return;
    }
    if (!event.stream || (stream && event.stream !== stream)) return;
    if (event.type !== 'data') { reconnect(); return; }
    try {
      if (!acceptFrame(JSON.parse(event.payload.data))) return;
      clearTimeout(retry); retry = null; delay = 1000;
      showPhase('live');
      if (background && notificationStream) {
        for (const note of model.takeNotifications(frame, 'tether', deliveredNotes)) {
          const { jobId, ...notice } = note;
          bridge.call('host.notify', { ...notice, activation: jobId }).catch(() => reportNotification(note.id, false));
        }
      }
    } catch (error) {
      showPhase(error.message.includes('protocol version') ? 'upgrade' : 'invalid');
    }
  };
  function postHub(path, body) {
    const url = baseURL + path;
    // The page cannot fetch. Tether blocks every http load; the host posts
    // only to a URL the manifest already granted.
    if (bridge) return bridge.call('network.post', { url, body });
    return fetch(url, { method: 'POST', mode: 'no-cors' });
  }
  function groupingNotSaved() {
    if (disposed) return;
    note.hidden = false;
    noteLabel.textContent = 'Could not save grouping preference';
  }
  function applyGroupLabel() {
    const title = model.groupModes.find(mode => mode.id === groupMode)?.title || 'Priority';
    const label = 'Group by ' + title;
    groupSelect.setAttribute('aria-label', label);
    groupSelect.title = label;
    groupControl.title = label;
  }
  refreshButton.addEventListener('click', () => {
    postHub('/v1/refresh').catch(() => { refreshButton.title = 'Could not reach Nerve hub'; });
  });
  clearButton.addEventListener('click', () => {
    if (clearButton.disabled) return;
    postHub('/v1/clear').catch(() => { note.hidden = false; noteLabel.textContent = 'Could not reach Nerve hub'; });
  });
  function openSettings() {
    bridge?.call('host.openSettings', {}).catch(() => {
      note.hidden = false;
      noteLabel.textContent = 'Could not open Nerve Settings';
    });
  }
  settingsButton.disabled = !bridge;
  settingsButton.addEventListener('click', openSettings);
  groupSelect.addEventListener('change', () => {
    groupMode = model.groupModes.some(mode => mode.id === groupSelect.value) ? groupSelect.value : 'priority';
    grouping.select(groupMode, settingsKnown ? preferences.group : undefined).catch(groupingNotSaved);
    applyGroupLabel();
    render();
  });
  search.addEventListener('input', render);
  retryButton.addEventListener('click', () => {
    if (sharedPanel) { bridge.call('host.retryPanel', {}).catch(() => {}); return; }
    clearTimeout(retry); retry = null; delay = 1000; connect();
  });
  document.addEventListener('keydown', event => {
    if (bridge && (event.metaKey || event.ctrlKey) && event.key === ',') {
      event.preventDefault(); openSettings(); return;
    }
    if (event.target === groupSelect) return;
    if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'f') {
      event.preventDefault(); searchBox.hidden = false; search.focus(); search.select(); return;
    }
    if (event.key === 'Escape') {
      if (search.value) { search.value = ''; render(); }
      else if (!searchBox.hidden) { searchBox.hidden = true; search.blur(); }
      else {
        const row = document.activeElement?.closest('details[open]');
        if (row) {
          row.open = false; row.parentElement?.querySelector('.jump')?.focus();
        } else if (popup) {
          bridge.call('host.dismissPanel', {}).catch(() => {});
        } else return;
      }
      event.preventDefault(); event.stopPropagation(); return;
    }
    if (!['ArrowUp', 'ArrowDown', 'Home', 'End'].includes(event.key) || event.target === search
      || event.metaKey || event.ctrlKey || event.altKey || event.shiftKey) return;
    const toggles = [...container.querySelectorAll('.jump')];
    if (!toggles.length) return;
    const index = toggles.indexOf(document.activeElement);
    const next = event.key === 'Home' ? 0 : event.key === 'End' ? toggles.length - 1
      : index < 0 ? (event.key === 'ArrowUp' ? toggles.length - 1 : 0)
      : Math.min(toggles.length - 1, Math.max(0, index + (event.key === 'ArrowDown' ? 1 : -1)));
    event.preventDefault(); toggles[next].focus();
  });
  let heightObserver;
  if (popup) {
    let height = 0;
    heightObserver = new ResizeObserver(() => {
      const next = Math.min(720, Math.ceil(document.body.getBoundingClientRect().height));
      if (next <= 0 || next === height) return;
      height = next;
      bridge.call('host.panelHeight', { height }).catch(() => {});
    });
    heightObserver.observe(document.body);
  }
  if (background) reducedMotion.addEventListener('change', report);
  window.addEventListener('pagehide', () => {
    disposed = true; clearTimeout(retry); clearTimeout(settingsTimer);
    heightObserver?.disconnect();
    if (background) reducedMotion.removeEventListener('change', report);
    if (bridge) {
      bridge.onEvent = null;
      if (stream) bridge.call('network.closeStream', { stream }).catch(() => {});
    }
  });
  applySettings({}, false);
  if (!bridge) { phase = 'unavailable'; render(); }
  else if (background) {
    ensureHub(); connect();
    // The first Hub configuration happens in refreshSettings, after the remembered settings load.
    Promise.race([notificationMemory.load().catch(() => {}),
      new Promise(done => setTimeout(done, memoryLoadLimit))]).then(refreshSettings);
  }
  else {
    render();
    Promise.all([
      readPanelState().then(() => { sharedPanel = true; }).catch(() => connect()),
      grouping.load().catch(() => {}),
    ]).then(() => {
      if (!disposed) { applyGrouping(); render(); }
    });
  }
})();

'use strict';
// Nervi's background page. It reads the hub, and hands Cordis what to draw:
// the ribbon (`host.status`), the tab marks (`host.tabIndicators`) and the
// list over the ribbon (`panel.set`). Cordis draws all three; this page has
// no view of its own.
(() => {
  const model = globalThis.NerviModel;
  const bridge = globalThis.cordis;
  if (!bridge?.background) return;
  const grouping = model.groupingPreference(bridge.storage);
  const notificationMemory = model.notificationMemory(bridge.storage);
  // Storage that never answers must not hold back notification settings.
  const memoryLoadLimit = 2000;
  // Relative times in the list ("3 min ago") are redrawn this often.
  const clockTick = 30000;
  const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)');
  const darkScheme = window.matchMedia('(prefers-color-scheme: dark)');
  const baseURL = 'http://127.0.0.1:17890';
  const endpoint = baseURL + '/v1/stream?surface=cordis';
  const deliveredNotes = new Set();
  let instance, revision = -1, stream;
  let summary = {}, current = [], machines = [], phase = 'connecting';
  let frame, preferences = model.preferences(), rawSettings = {}, settingsSignature;
  let authorized = false, permissionRequested = false, configured, settingsTimer, clockTimer;
  let notificationUpgradeBlocked = false, notificationStream = false;
  // Why Cordis cannot show notifications, when that is the person's to fix.
  let settingsProblem = '', settingsError = null, listProblem = '';
  let selectedJob, settingsKnown = false, groupMode = 'priority';
  const expanded = new Set();
  let presses = new Map(), lastEnsure = -Infinity;
  let disposed = false, pending = false, retry = null, delay = 1000;
  const lastReport = new Map();
  const phases = {
    connecting: 'Connecting to Nervi hub',
    live: 'Connected',
    offline: 'Hub unavailable · last snapshot retained · reconnect or run nervi-hub ensure',
    denied: 'Network access denied · allow Nervi in Cordis Settings → Extensions, then reconnect',
    upgrade: 'Upgrade Nervi hub · protocol version 2 required · reconnect after upgrading',
    invalid: 'Invalid hub snapshot · last valid snapshot retained · reconnect',
  };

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
    groupMode = grouping.mode(settingsKnown ? preferences.group : undefined);
  }

  // Each call to the host only when what it carries changed.
  function send(method, payload) {
    const signature = JSON.stringify(payload);
    if (lastReport.get(method) === signature) return;
    lastReport.set(method, signature);
    bridge.call(method, payload).catch(error => {
      console.error(`Nervi: ${method} refused`, error);
      if (lastReport.get(method) === signature) lastReport.delete(method);
    });
  }
  function report() {
    const dark = darkScheme.matches;
    const live = phase === 'live';
    send('host.status', model.status(current, live, summary, preferences, reducedMotion.matches, settingsProblem, dark));
    send('host.tabIndicators', live ? model.tabIndicators(frame, model.shown(preferences.palette, dark)) : []);
    const list = model.panel({
      jobs: current, machines, summary, phase, phaseLabel: phases[phase],
      problem: listProblem || settingsProblem, prefs: preferences, group: groupMode, expanded,
      selected: selectedJob, dark, now: Date.now(), localMachine: frame?.machineId,
    });
    presses = list.presses;
    send('panel.set', list.panel);
  }
  function showPhase(next) {
    phase = next;
    settingsProblem = currentSettingsProblem();
    report();
  }
  function currentSettingsProblem() {
    return model.settingsProblem(settingsError, { live: phase === 'live',
      wanted: model.notificationPreferences(notificationSettings(), true, 0).enabled });
  }
  function say(problem) {
    listProblem = problem; report();
  }

  // Where a job lives: its terminal, its workspace, or its editor. The list closes once it is there.
  async function openJob(job) {
    const place = model.jump(job);
    const payload = {};
    if (place.target) payload.target = place.target;
    if (place.directory) payload.directory = place.directory;
    if (place.url) payload.url = place.url;
    if (!payload.target && !payload.directory && !payload.url) {
      say('No location available for this job');
      return;
    }
    const { focused } = await bridge.call('host.focus', payload);
    if (focused === 'none') say('Could not locate this job');
    else await bridge.call('host.dismissPanel', {});
  }
  function regroup(mode) {
    groupMode = mode;
    grouping.select(mode, settingsKnown ? preferences.group : undefined)
      .catch(() => say('Could not save grouping preference'));
  }
  function press(id) {
    listProblem = '';
    const target = presses.get(id);
    switch (target?.kind ?? id) {
      case 'group': regroup(model.nextGroup(groupMode)); break;
      case 'refresh':
        if (phase === 'live') postHub('/v1/refresh').catch(() => say('Could not reach Nervi hub'));
        else { clearTimeout(retry); retry = null; delay = 1000; notificationUpgradeBlocked = false; ensureHub(); connect(); }
        break;
      case 'clear': postHub('/v1/clear').catch(() => say('Could not reach Nervi hub')); break;
      case 'settings': bridge.call('host.openSettings', {}).catch(() => say('Could not open Nervi Settings')); break;
      case 'open':
        selectedJob = target.job.id;
        openJob(target.job).catch(() => say('Could not open this job'));
        break;
      case 'more':
        if (expanded.has(target.job.id)) expanded.delete(target.job.id);
        else expanded.add(target.job.id);
        break;
      case 'copy':
        bridge.call('host.copyText', { text: model.copyText(target.job) }).catch(() => say('Could not copy'));
        break;
      case 'logs':
        bridge.call('host.revealFile', { path: target.job.location.logPath }).catch(() => say('Could not show the log'));
        break;
      default: return;
    }
    report();
  }
  // A notification the person clicked: Cordis has opened the list; show and open its job.
  function activate(jobId) {
    selectedJob = jobId;
    const job = current.find(item => item.id === jobId);
    if (job) {
      expanded.add(job.display.role === 'member' && job.display.groupId ? job.display.groupId : job.id);
      openJob(job).catch(() => say('Could not open this job'));
    } else say('This job is no longer in the list');
    report();
  }

  // Before any real snapshot, the last remembered companion settings stand in for it.
  function notificationSettings() {
    return notificationMemory.settings(rawSettings, settingsKnown);
  }
  async function configureNotifications(force = false) {
    const settings = model.notificationPreferences(notificationSettings(), authorized, -new Date().getTimezoneOffset());
    const signature = JSON.stringify(settings);
    if (!force && configured === signature) return;
    await bridge.call('network.put', { url: baseURL + '/v1/clients/cordis', body: settings });
    configured = signature;
  }
  async function readSettings() {
    const snapshot = await bridge.call('host.settingsSnapshot', {});
    const before = JSON.stringify([settingsSignature, settingsKnown]);
    if (snapshot !== null) applySettings(snapshot || {});
    if (JSON.stringify([settingsSignature, settingsKnown]) !== before) report();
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
  // PUT /v1/clients/cordis. A failure the person can act on is said beside
  // the counts until a PUT succeeds (`model.settingsProblem`).
  async function sendNotificationSettings() {
    settingsError = null;
    try {
      await configureNotifications();
    } catch (error) {
      settingsError = error;
    }
    const problem = currentSettingsProblem();
    if (problem !== settingsProblem) { settingsProblem = problem; report(); }
    return !settingsError;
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
  function ensureHub() {
    if (Date.now() - lastEnsure < 15000) return;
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
    if (disposed || pending) return;
    pending = true;
    showPhase('connecting');
    try {
      if (stream) {
        const previous = stream; stream = null;
        await bridge.call('network.closeStream', { stream: previous }).catch(() => {});
      }
      if (disposed) return;
      notificationStream = false;
      if (authorized && !notificationUpgradeBlocked) {
        try { await configureNotifications(true); notificationStream = true; } catch (_) {}
      }
      let opened;
      if (notificationStream) {
        try {
          opened = await bridge.call('network.stream', { url: endpoint + '&instanceId=cordis&notifications=true' });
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
    if (instance && instance !== next.hubInstanceId) {
      deliveredNotes.clear(); configured = undefined;
    }
    instance = next.hubInstanceId; revision = next.revision;
    current = jobs; summary = next.summary || {}; machines = next.machines || [];
    frame = next;
    for (const id of expanded) if (!current.some(job => job.id === id)) expanded.delete(id);
    return true;
  }
  function reportNotification(id, delivered) {
    postHub('/v1/notifications/result', { id, delivered }).catch(() => {});
  }
  function postHub(path, body) {
    // The page cannot fetch. Cordis blocks every http load; the host posts
    // only to a URL the manifest already granted.
    return bridge.call('network.post', { url: baseURL + path, body });
  }
  bridge.onEvent = event => {
    if (disposed) return;
    switch (event.type) {
      case 'panel': press(event.id); return;
      case 'notificationPermission':
        authorized = event.authorized;
        if (authorized && !notificationStream && !notificationUpgradeBlocked) connect();
        return;
      case 'notificationResult':
        reportNotification(event.id, event.delivered); return;
      case 'notificationActivation': activate(event.token); return;
      case 'data': case 'end': case 'error': break;
      default: return;
    }
    if (!event.stream || (stream && event.stream !== stream)) return;
    if (event.type !== 'data') { reconnect(); return; }
    try {
      if (!acceptFrame(JSON.parse(event.payload.data))) return;
      clearTimeout(retry); retry = null; delay = 1000;
      showPhase('live');
      if (notificationStream) {
        for (const note of model.takeNotifications(frame, 'cordis', deliveredNotes)) {
          const { jobId, ...notice } = note;
          bridge.call('host.notify', { ...notice, activation: jobId }).catch(() => reportNotification(note.id, false));
        }
      }
    } catch (error) {
      showPhase(error.message.includes('protocol version') ? 'upgrade' : 'invalid');
    }
  };
  reducedMotion.addEventListener('change', report);
  darkScheme.addEventListener('change', report);
  clockTimer = setInterval(report, clockTick);
  window.addEventListener('pagehide', () => {
    disposed = true; clearTimeout(retry); clearTimeout(settingsTimer); clearInterval(clockTimer);
    reducedMotion.removeEventListener('change', report);
    darkScheme.removeEventListener('change', report);
    bridge.onEvent = null;
    if (stream) bridge.call('network.closeStream', { stream }).catch(() => {});
  });
  applySettings({}, false);
  grouping.load().catch(() => {}).then(() => {
    if (!disposed) { groupMode = grouping.mode(settingsKnown ? preferences.group : undefined); report(); }
  });
  ensureHub(); connect();
  // The first Hub configuration happens in refreshSettings, after the remembered settings load.
  Promise.race([notificationMemory.load().catch(() => {}),
    new Promise(done => setTimeout(done, memoryLoadLimit))]).then(refreshSettings);
})();

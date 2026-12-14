// Mock Tauri backend for the Tools UI. Injected before the page loads.
// window.__mock.on(cmd, fn) overrides a command; fn may return a promise
// (use window.__mock.later(ms, value) to control response order).
(() => {
  const CATALOG = __CATALOG__;
  const ENGINES = __ENGINES__;
  const callbacks = {};
  const listeners = {};
  let next = 1;
  const app = (id, extra = {}) => {
    const entry = CATALOG.apps.find((a) => a.id === id);
    return {
      id, name: entry.name, pitch: entry.pitch, tagline: entry.tagline ?? entry.pitch, releasesUrl: `https://github.com/${entry.repo}/releases`,
      version: '1.0.0', managed: true, installed: true, running: false, starting: false, onDemand: entry.resident === false, channel: 'stable', healthy: true,
      startAtLogin: false, loginSupported: true, executable: `/home/u/Applications/Arcade/${id}.AppImage`,
      dataFolders: [`/home/u/.config/${id}`], reason: null, description: entry.description, category: entry.category,
      icon: entry.icon, platforms: entry.platforms, minTools: entry.minTools, installReason: null,
      installSupported: true, installationClass: 'managed', adoptsOnUpdate: false, rollbackVersion: null, rollbackBuild: null, withdrawn: null, installedChannel: 'stable', ...extra,
    };
  };
  const state = {
    apps: CATALOG.apps.map((a) => app(a.id)),
    preferences: {
      linkEnabled: true, channels: {}, updates: { enabled: true, autoUpdate: {} },
      notificationsEnabled: true, theme: 'light', onboardingComplete: true,
      // This release's What's new is read, so screens show the plain Home (WhatsNew has its own check).
      whatsNewSeen: __TOOLS_MINOR__,
    },
    updates: { schema: 1, lastCheck: null, lastSuccess: null, lastFailure: null, apps: {} },
  };
  // The Everywhere page: helper shipped but stopped, two pinned actions, one job two apps offer.
  const action = (reference, title, app) => ({ reference, title, app });
  const EVERYWHERE = {
    helper: { shipped: '1.1.0', running: null, fileManagers: ['Files (Nautilus)', 'Dolphin'], browsers: [] },
    actions: [
      action('arcade.box/compress', 'Compress', 'Arcade Box'), action('arcade.box/extract', 'Extract here', 'Arcade Box'),
      action('arcade.lens/text', 'Copy text from image', 'Arcade Lens'), action('arcade.look/convert', 'Convert image', 'Arcade Look'),
      action('arcade.find/search', 'Search in folder', 'Arcade Find'),
    ],
    pinned: ['arcade.box/extract', 'arcade.box/compress'], maxPins: 8, outputFolder: '/home/u/Arcade', askWhere: false,
    browsers: [
      { name: 'Chrome', family: 'chromium', reached: true, connected: { at: 1795900000, extension: '1.0.0' }, waiting: false },
      { name: 'Brave', family: 'chromium', reached: true, connected: null, waiting: false },
      { name: 'Zen', family: 'firefox', reached: true, connected: null, waiting: false },
    ],
    jobs: [{ job: 'image.text', choices: [action('arcade.lens/text', 'Copy text from image', 'Arcade Lens'), action('arcade.look/text', 'Copy text from image', 'Arcade Look')], chosen: null }],
  };
  const everywhere = () => {
    const E = EVERYWHERE;
    const pins = [...E.pinned.map((r) => ({ ...E.actions.find((a) => a.reference === r), pinned: true })), ...E.actions.filter((a) => !E.pinned.includes(a.reference)).map((a) => ({ ...a, pinned: false }))];
    return { helper: { ...E.helper }, pins, maxPins: E.maxPins, outputFolder: E.outputFolder, askWhere: E.askWhere, jobs: structuredClone(E.jobs), browsers: structuredClone(E.browsers) };
  };
  const defaults = {
    initialize: () => ({ apps: state.apps, preferences: state.preferences, updates: state.updates, selected: null, diagnostics: [], testing: false }),
    list_apps: () => state.apps,
    update_state: () => state.updates,
    preferences: () => state.preferences,
    tools_app: () => ({ ...app('arcade.box'), id: 'arcade.tools', name: 'Arcade Tools', version: '0.2.1' }),
    self_install_proposal: () => null,
    shortcuts_index: () => null,
    rebuild_shortcut_index: () => ({ error: null }),
    set_app_shortcut: () => ({ applied: true, via: 'hyprland' }),
    start_shortcut_recording: () => false,
    stop_shortcut_recording: () => null,
    check_shortcut_conflict: () => null,
    tour_watch: () => ({ live: false }),
    tour_stop: () => null,
    set_tour: () => null,
    whats_new_seen: () => null,
    mac_shortcut_plan: () => [],
    window_material: () => null,
    print_page: () => null,
    shortcut_labels: () => ({}),
    catalog_data: () => ({ catalog: CATALOG, engines: ENGINES }),
    tray_ui_intent: () => null,
    tray_get_settings: () => ({ preferences: { hostIcons: true, excluded: [], showUpdateBadge: true, startAtLogin: true, shortcutsEnabled: true, shortcut: 'Super+Slash' }, apps: [], loginAvailable: true, defaultShortcut: 'Super+/', shortcutStatus: { accelerator: 'Super+Slash', available: true, via: null, hint: null, error: null } }),
    update_history: () => [],
    list_connections: () => ({ linkEnabled: true, peers: [] }),
    everywhere_page: () => everywhere(),
    everywhere_start: () => { EVERYWHERE.helper.running = EVERYWHERE.helper.shipped; return everywhere(); },
    everywhere_choose_folder: () => '/home/user/Arcade results',
    everywhere_add_browser: ({ browser }) => {
      const row = EVERYWHERE.browsers.find((b) => b.name === browser);
      row.waiting = true;
      return row.family === 'chromium'
        ? { browser, family: 'chromium', version: '1.0.0', path: '/home/user/.local/share/arcade/tools/browser-extension/chromium', page: 'chrome://extensions' }
        : { browser, family: 'firefox', version: '1.0.0', path: '/home/user/.local/share/arcade/tools/browser-extension/arcade-1.0.0.xpi', page: null };
    },
    everywhere_change: ({ change }) => {
      if (change.kind === 'pins') EVERYWHERE.pinned = change.references;
      if (change.kind === 'output') Object.assign(EVERYWHERE, { outputFolder: change.folder, askWhere: change.askWhere });
      if (change.kind === 'jobDefault') EVERYWHERE.jobs.find((job) => job.job === change.job).chosen = change.reference;
      return everywhere();
    },
    dashboard: () => ({ apps: [], totalMemoryBytes: 0, totalCpuPercent: 0 }),
    health: () => [],
    list_learn_apps: () => CATALOG.apps.map((a) => ({ id: a.id, name: a.name, installedVersion: '1.0.0', docsVersion: '1.0.0', available: true, source: 'bundled', needsFetch: false, docsUrl: '' })),
    docs_pages: ({ id }) => [{ path: `${id}/index.md`, title: `${id} intro` }],
    read_doc: ({ id, path }) => ({ app: id, version: '1.0.0', path, title: path, html: `<p>BODY:${id}</p>`, source: 'bundled', needsFetch: false }),
    search_docs: ({ query }) => [{ app: 'arcade.find', version: '1.0.0', path: 'x.md', title: `HIT:${query}`, snippet: '', score: 1 }],
    release_history: ({ id }) => [{ version: `${id}-9.0`, publishedAt: '2026-10-01', prerelease: false, html: '' }],
    render_markdown: ({ markdown }) => `<p>${markdown}</p>`,
    list_engines: () => [],
    list_bundles: () => [],
    ui_rendered: () => null,
    check_release: ({ id }) => ({ id, version: '2.0.0', channel: 'stable', file: 'x.AppImage', notes: 'notes', updateAvailable: true }),
  };
  const mock = {
    state, calls: [], handlers: {},
    on(cmd, fn) { this.handlers[cmd] = fn; },
    later(ms, value) { return new Promise((resolve) => setTimeout(() => resolve(typeof value === 'function' ? value() : value), ms)); },
    emit(event, payload) { (listeners[event] || []).forEach((id) => callbacks[id] && callbacks[id]({ event, payload, id: 0 })); },
    app,
  };
  window.__mock = mock;
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: 'main' }, currentWebview: { windowLabel: 'main', label: 'main' } },
    transformCallback(cb) { const id = next++; callbacks[id] = cb; return id; },
    unregisterCallback(id) { delete callbacks[id]; },
    convertFileSrc: (path) => path,
    async invoke(cmd, args = {}) {
      mock.calls.push([cmd, JSON.parse(JSON.stringify(args ?? {}))]);
      if (cmd === 'plugin:event|listen') { (listeners[args.event] ||= []).push(args.handler); return args.handler; }
      if (cmd.startsWith('plugin:')) return null;
      const handler = mock.handlers[cmd] ?? defaults[cmd];
      if (!handler) return null;
      return handler(args);
    },
  };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
})();

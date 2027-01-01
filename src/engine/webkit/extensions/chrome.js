// Gives the scripts of one extension the part of `chrome` that Brume knows how to answer. WebKitGTK has no function that
// runs an extension.

((config) => {
  const { id, manifest, language, role, isNew } = config;
  const origin = `chrome-extension://${id}/`;
  const door = webkit.messageHandlers[config.door];
  // Only the page itself has it: a frame, or a site that says the same name, is not believed.
  const proof = globalThis.brumeProof;
  delete globalThis.brumeProof;
  const unique = () => Array.from(crypto.getRandomValues(new Uint8Array(16)), (byte) => byte.toString(16).padStart(2, "0")).join("");
  /** Never told to anybody else: with it, a frame of the same page could listen in the place of this one. */
  const frame = unique();
  const isTop = window === window.top;

  async function ask(op, values) {
    const answer = JSON.parse(await door.postMessage(JSON.stringify({ ...values, op, frame, proof, url: location.href })));
    if (answer.error) throw new Error(answer.error);
    return answer.value;
  }

  let lastError;
  /** Chrome answers with a promise, or calls the function that comes last. */
  const either = (work) => (...given) => {
    const callback = typeof given.at(-1) === "function" ? given.pop() : null;
    let promise;
    try {
      promise = Promise.resolve(work(...given));
    } catch (error) {
      promise = Promise.reject(error);
    }
    if (!callback) return promise;
    promise.then(callback, (error) => {
      lastError = { message: error.message };
      try {
        callback();
      } finally {
        lastError = undefined;
      }
    });
  };

  const heard = new WeakMap();
  function event() {
    const listeners = new Set();
    const it = {
      addListener: (listener) => void listeners.add(listener),
      removeListener: (listener) => void listeners.delete(listener),
      hasListener: (listener) => listeners.has(listener),
      hasListeners: () => listeners.size > 0,
    };
    heard.set(it, listeners);
    return it;
  }
  const fire = (event, ...values) =>
    [...heard.get(event)].map((listener) => {
      try {
        return listener(...values);
      } catch (error) {
        console.error(error);
      }
    });
  /** Functions that do nothing here, and events that never come. */
  const quiet = (functions, events = []) =>
    Object.fromEntries([...functions.map((name) => [name, either(async () => {})]), ...events.map((name) => [name, event()])]);

  const [onMessage, onConnect, onInstalled, onStartup] = [event(), event(), event(), event()];

  function hear({ call, message, sender }) {
    let isOver = false;
    const answer = (value) => {
      if (isOver) return;
      isOver = true;
      ask("answer", { call, value });
    };
    const kept = fire(onMessage, message, sender, answer);
    for (const promise of kept) if (typeof promise?.then === "function") promise.then(answer, () => answer());
    if (isOver || kept.some((it) => it === true || typeof it?.then === "function")) return;
    isOver = true;
    ask("answer", { call, none: true });
  }

  const ports = new Map();
  function open(key, name, sender) {
    const port = {
      name,
      sender,
      onMessage: event(),
      onDisconnect: event(),
      postMessage(message) {
        if (!ports.has(key)) throw new Error("Attempting to use a disconnected port object");
        ask("port", { port: key, message });
      },
      disconnect() {
        if (ports.delete(key)) ask("disconnect", { port: key });
      },
    };
    ports.set(key, port);
    return port;
  }
  function connect(values, name = "") {
    const key = unique();
    const port = open(key, name);
    ask("connect", { port: key, name, ...values });
    return port;
  }
  function closed(key) {
    const port = ports.get(key);
    if (ports.delete(key)) fire(port.onDisconnect, port);
  }

  const onChanged = event();
  const areas = {};
  for (const area of ["local", "sync", "session", "managed"]) {
    const names = (keys) => (keys == null ? null : typeof keys === "string" ? [keys] : Array.isArray(keys) ? keys : Object.keys(keys));
    const defaults = (keys) => (keys && typeof keys === "object" && !Array.isArray(keys) ? keys : {});
    const change = (action) => either((given) => ask("storage", { area, action, given }));
    areas[area] = {
      get: either(async (keys) => ({ ...defaults(keys), ...(await ask("storage", { area, action: "get", given: names(keys) })) })),
      set: change("set"),
      remove: either((keys) => ask("storage", { area, action: "remove", given: names(keys) })),
      clear: change("clear"),
      getBytesInUse: either(async () => 0),
      setAccessLevel: either(async ({ accessLevel }) => {
        if (area === "session") await ask("share-session", { isShared: accessLevel === "TRUSTED_AND_UNTRUSTED_CONTEXTS" });
      }),
      onChanged: event(),
      QUOTA_BYTES: 10_485_760,
    };
  }

  const messages = new Map(Object.entries(config.messages).map(([name, it]) => [name.toLowerCase(), it]));
  function getMessage(name, given = []) {
    const known = { "@@extension_id": id, "@@ui_locale": language, "@@bidi_dir": "ltr" }[name];
    if (known) return known;
    const found = messages.get(String(name).toLowerCase());
    if (!found) return "";
    const parts = Object.entries(found.placeholders ?? {}).map(([key, part]) => [key.toLowerCase(), part.content]);
    const contents = Object.fromEntries(parts);
    const values = [given].flat();
    return found.message
      .replace(/\$([\w@]+)\$/g, (_, key) => contents[key.toLowerCase()] ?? "")
      .replace(/\$(\d)/g, (_, number) => values[number - 1] ?? "")
      .replaceAll("$$", "$");
  }

  const getURL = (path) => new URL(path, origin).href;
  const nobody = () => {
    throw new Error("Could not establish connection. Receiving end does not exist.");
  };
  const isOther = (given) => given.length > 1 && (given[0] == null || /^[a-p]{32}$/.test(given[0]));
  const runtime = {
    id,
    get lastError() {
      return lastError;
    },
    getManifest: () => structuredClone(manifest),
    getURL,
    sendMessage: either((...given) => {
      const other = isOther(given) ? given.shift() : null;
      return other && other !== id ? nobody() : ask("send", { message: given[0] });
    }),
    connect(...given) {
      return connect({}, given.find((it) => it && typeof it === "object")?.name);
    },
    getPlatformInfo: either(async () => ({ os: "linux", arch: "x86-64", nacl_arch: "x86-64" })),
    onMessage,
    onConnect,
    PlatformOs: { LINUX: "linux", MAC: "mac", WIN: "win", ANDROID: "android" },
  };
  const chrome = {
    runtime,
    i18n: {
      getMessage,
      getUILanguage: () => language,
      getAcceptLanguages: either(async () => [language]),
    },
    extension: {
      getURL,
      inIncognitoContext: false,
      isAllowedFileSchemeAccess: either(async () => false),
      isAllowedIncognitoAccess: either(async () => false),
    },
    storage: { ...areas, onChanged },
  };

  const onTab = event();
  const onVisit = event();
  const onButton = event();
  const like = (pattern, address) =>
    pattern === "<all_urls>" || new RegExp(`^${pattern.replace(/[.+?^${}()|[\]\\]/g, "\\$&").replaceAll("*", ".*")}$`).test(address);
  function addBackground() {
    const isSite = (it) => it.includes(":") || it === "<all_urls>";
    const mine = () => [manifest.permissions, manifest.host_permissions].flat().filter(Boolean);
    const tabs = (wanted = {}) =>
      ask("tabs").then((all) =>
        all.filter(
          (tab) =>
            ["active", "highlighted", "id"].every((key) => (wanted[key] ?? tab[key]) === tab[key]) &&
            // Its own pages are left out: `update` could not bring them in front, and it would open nothing.
            (!wanted.url || (tab.url && !tab.url.startsWith(origin) && [wanted.url].flat().some((pattern) => like(pattern, tab.url)))),
        ),
      );
    const show = (path) => ask("open", { address: getURL(path) });
    const within = (work) => either((...given) => work(typeof given[0] === "object" ? null : given.shift(), given[0] ?? {}));
    const settled = () => ({ get: either(async () => ({ value: undefined, levelOfControl: "not_controllable" })), set: either(async () => {}), clear: either(async () => {}), onChange: event() });
    const onAlarm = event();
    const alarms = new Map();
    function ring(name) {
      const alarm = alarms.get(name);
      if (!alarm) return;
      if (alarm.periodInMinutes) plan(alarm, alarm.periodInMinutes);
      else alarms.delete(name);
      fire(onAlarm, alarm);
    }
    function plan(alarm, minutes) {
      clearTimeout(alarm.timer);
      alarm.scheduledTime = Date.now() + minutes * 60_000;
      alarm.timer = setTimeout(ring, minutes * 60_000, alarm.name);
      alarms.set(alarm.name, alarm);
    }
    const listed = manifest.declarative_net_request?.rule_resources ?? [];
    const rulesets = new Set(listed.filter((it) => it.enabled).map((it) => it.id));
    const added = new Map();
    const chosen = (ids) => [...added.values()].filter(({ id }) => ids?.includes(id) ?? true);
    /** They are written like in the manifest. */
    function choose(scripts) {
      for (const it of scripts) added.set(it.id, it);
      const written = ({ matches, excludeMatches, js, css, allFrames, runAt, world }) => ({ matches, exclude_matches: excludeMatches, js, css, all_frames: allFrames, run_at: runAt, world });
      return ask("scripts", { scripts: chosen().map(written) });
    }
    const window = { id: 1, focused: true, type: "normal", state: "normal", incognito: false };
    const button = () => ({
      ...quiet(["setIcon", "setTitle", "setBadgeText", "setBadgeBackgroundColor", "setBadgeTextColor", "setPopup", "getTitle", "getPopup", "enable", "disable", "show", "hide"]),
      onClicked: onButton,
    });
    Object.assign(runtime, quiet(["setUninstallURL", "requestUpdateCheck"], ["onSuspend", "onUpdateAvailable", "onMessageExternal", "onConnectExternal"]), {
      onInstalled,
      onStartup,
      openOptionsPage: either(() => show(manifest.options_ui?.page ?? manifest.options_page)),
      reload() {},
      sendNativeMessage: either(async () => {
        throw new Error("Specified native messaging host not found.");
      }),
      connectNative() {
        const port = open(unique(), "");
        setTimeout(() => {
          lastError = { message: "Specified native messaging host not found." };
          port.onDisconnect && fire(port.onDisconnect, port);
          lastError = undefined;
        });
        return { ...port, postMessage() {}, disconnect() {} };
      },
    });
    Object.assign(chrome.extension, { getBackgroundPage: () => globalThis, getViews: () => [globalThis] });
    Object.assign(chrome, {
      tabs: {
        ...quiet(["update", "remove", "reload", "removeCSS", "captureVisibleTab"], ["onActivated", "onCreated", "onRemoved", "onReplaced", "onMoved", "onAttached", "onDetached", "onHighlighted"]),
        TAB_ID_NONE: -1,
        create: either(({ url } = {}) => url && show(url)),
        onUpdated: onTab,
        query: either(tabs),
        get: either(async (tab) => (await tabs({ id: tab }))[0] ?? nobody()),
        getCurrent: either(async () => {}),
        sendMessage: either((tab, message, { frameId } = {}) => ask("send", { tab, frameId, message })),
        connect: (tab, { name, frameId } = {}) => connect({ tab, frameId }, name),
        insertCSS: within((tab, { code, file, cssOrigin }) => ask("css", { tab, code, files: [file ?? []].flat(), isUser: cssOrigin === "user" })),
        executeScript: within((tab, { code, file }) => ask("run", { tab, code, files: [file ?? []].flat() }).then((value) => [value])),
      },
      scripting: {
        ...quiet(["removeCSS"]),
        getRegisteredContentScripts: either(async ({ ids } = {}) => chosen(ids).map((it) => structuredClone(it))),
        registerContentScripts: either((scripts) => {
          if (scripts.some(({ id }) => added.has(id))) throw new Error("Duplicate script ID");
          return choose(scripts);
        }),
        updateContentScripts: either((scripts) => choose(scripts.map((it) => ({ ...added.get(it.id), ...it })))),
        unregisterContentScripts: either(({ ids } = {}) => {
          for (const { id } of chosen(ids)) added.delete(id);
          return choose([]);
        }),
        insertCSS: either(({ target, css, files = [], origin }) => ask("css", { tab: target.tabId, code: css, files, isUser: origin === "USER" })),
        executeScript: either(({ target, func, args = [], files = [], world }) =>
          ask("run", { tab: target.tabId, files, world, code: func && `(${func})(...${JSON.stringify(args)})` }).then((result) => [{ frameId: 0, result }]),
        ),
      },
      windows: {
        ...quiet(["create", "update"], ["onFocusChanged", "onCreated", "onRemoved"]),
        WINDOW_ID_NONE: -1,
        WINDOW_ID_CURRENT: -2,
        get: either(async () => window),
        getCurrent: either(async () => window),
        getLastFocused: either(async () => window),
        getAll: either(async () => [window]),
      },
      alarms: {
        create(...given) {
          const [name, { when, delayInMinutes, periodInMinutes }] = typeof given[0] === "string" ? given : ["", given[0]];
          plan({ name, periodInMinutes }, when ? Math.max(when - Date.now(), 0) / 60_000 : (delayInMinutes ?? periodInMinutes ?? 0));
        },
        get: either(async (name = "") => alarms.get(name)),
        getAll: either(async () => [...alarms.values()]),
        clear: either(async (name = "") => {
          clearTimeout(alarms.get(name)?.timer);
          return alarms.delete(name);
        }),
        clearAll: either(async () => alarms.clear()),
        onAlarm,
      },
      permissions: {
        ...quiet([], ["onAdded", "onRemoved"]),
        contains: either(async ({ permissions = [], origins = [] }) => [...permissions, ...origins].every((it) => mine().includes(it))),
        getAll: either(async () => ({ permissions: mine().filter((it) => !isSite(it)), origins: mine().filter(isSite) })),
        request: either(async () => false),
        remove: either(async () => false),
      },
      action: button(),
      browserAction: button(),
      pageAction: button(),
      // Its rules are read by nobody: nothing is blocked before it leaves.
      declarativeNetRequest: {
        ...quiet(["updateDynamicRules", "updateSessionRules", "setExtensionActionOptions"]),
        ...Object.fromEntries(["getDynamicRules", "getSessionRules"].map((name) => [name, either(async () => [])])),
        getEnabledRulesets: either(async () => [...rulesets]),
        updateEnabledRulesets: either(async ({ disableRulesetIds = [], enableRulesetIds = [] }) => {
          for (const it of disableRulesetIds) rulesets.delete(it);
          for (const it of enableRulesetIds) rulesets.add(it);
        }),
        getMatchedRules: either(async () => ({ rulesMatchedInfo: [] })),
        getAvailableStaticRuleCount: either(async () => 0),
        isRegexSupported: either(async () => ({ isSupported: false })),
      },
      commands: { ...quiet([], ["onCommand"]), getAll: either(async () => []) },
      contextMenus: { ...quiet(["update", "remove", "removeAll"], ["onClicked"]), create: (it) => it.id ?? 1 },
      cookies: { ...quiet(["get", "set", "remove"], ["onChanged"]), getAll: either(async () => []), getAllCookieStores: either(async () => []) },
      notifications: quiet(["create", "clear", "update"], ["onClicked", "onClosed", "onButtonClicked"]),
      privacy: Object.fromEntries(["network", "services", "websites"].map((name) => [name, new Proxy({}, { get: settled })])),
      webNavigation: {
        ...quiet([], ["onCompleted", "onCreatedNavigationTarget", "onDOMContentLoaded", "onErrorOccurred", "onHistoryStateUpdated", "onReferenceFragmentUpdated"]),
        onBeforeNavigate: onVisit,
        onCommitted: onVisit,
        getFrame: either(async ({ tabId }) => (await tabs({ id: tabId })).map(({ url }) => ({ url, parentFrameId: -1 }))[0]),
        getAllFrames: either(async ({ tabId }) => (await tabs({ id: tabId })).map(({ url }) => ({ url, frameId: 0, parentFrameId: -1 }))),
      },
      // Nothing of the engine tells what a page asks for before it leaves.
      webRequest: {
        ...quiet(["handlerBehaviorChanged"], ["onBeforeRequest", "onBeforeSendHeaders", "onSendHeaders", "onHeadersReceived", "onAuthRequired", "onResponseStarted", "onBeforeRedirect", "onCompleted", "onErrorOccurred"]),
        ...Object.fromEntries(["BeforeRequest", "BeforeSendHeaders", "HeadersReceived", "ResponseStarted"].map((name) => [`On${name}Options`, {}])),
        ResourceType: Object.fromEntries("main_frame sub_frame stylesheet script image font object xmlhttprequest ping csp_report media websocket other".split(" ").map((type) => [type.toUpperCase(), type])),
      },
    });
  }

  const HEAR = {
    message: hear,
    connect: ({ port, name, sender }) => fire(onConnect, open(port, name, sender)),
    port: ({ port, message }) => ports.has(port) && fire(ports.get(port).onMessage, message, ports.get(port)),
    disconnect: ({ port }) => closed(port),
    pressed: ({ tab }) => fire(onButton, tab),
    changed({ area, changes }) {
      fire(onChanged, changes, area);
      fire(areas[area].onChanged, changes, area);
    },
    visited({ tab, status }) {
      if (status === "loading") fire(onVisit, { tabId: tab.id, frameId: 0, parentFrameId: -1, url: tab.url, timeStamp: Date.now(), transitionType: "link", transitionQualifiers: [] });
      fire(onTab, tab.id, status === "loading" ? { status, url: tab.url } : { status }, tab);
    },
  };
  async function listen() {
    for (let arrives = true; ; arrives = false) {
      const all = await ask("next", { arrives }).catch(() => null);
      if (!all) return;
      for (const news of all) HEAR[news.kind](news);
    }
  }

  globalThis.chrome = chrome;
  // Every script counts on it in Chrome, and WebKitGTK does not have it.
  globalThis.requestIdleCallback ??= (work) => setTimeout(() => work({ didTimeout: false, timeRemaining: () => 10 }), 1);
  globalThis.cancelIdleCallback ??= clearTimeout;
  // An extension that is also for Firefox can use the name that it has there.
  if (manifest.browser_specific_settings ?? manifest.applications) globalThis.browser = chrome;
  if (role === "page") {
    listen();
    // The engine shows a page that it kept in memory.
    addEventListener("pageshow", ({ persisted }) => persisted && listen());
    if (isTop) addEventListener("load", () => ask("loaded"), { once: true });
    return;
  }
  addBackground();
  addEventListener("error", ({ message, filename, lineno }) => ask("log", { text: `${message} (${filename}:${lineno})` }));
  addEventListener("unhandledrejection", ({ reason }) => ask("log", { text: `${reason} ${reason?.stack ?? ""}` }));
  if (role === "own") {
    Object.assign(chrome.extension, { getBackgroundPage: () => null });
    return void listen();
  }
  // One script after the other, in the same place, like a worker does.
  globalThis.importScripts = (...addresses) => {
    for (const address of addresses) {
      const request = new XMLHttpRequest();
      request.open("GET", address, false);
      request.send();
      const script = document.createElement("script");
      script.text = request.responseText;
      document.documentElement.append(script);
      script.remove();
    }
  };
  globalThis.skipWaiting = async () => {};
  globalThis.clients = { claim: async () => {}, matchAll: async () => [] };
  // What the pages say waits until the code of the extension can hear it.
  addEventListener("load", () =>
    setTimeout(() => {
      if (isNew) fire(onInstalled, { reason: "install" });
      fire(onStartup);
      listen();
    }),
  );
})

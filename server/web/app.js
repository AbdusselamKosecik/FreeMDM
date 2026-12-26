/** Languages with a file in lang/, in the order of the menu. */
const LANGUAGES = {
  tr: "Türkçe", en: "English", de: "Deutsch", fr: "Français", it: "Italiano", bg: "Български",
  az: "Azərbaycanca", hy: "Հայերեն", ka: "ქართული", ar: "العربية", ur: "اردو",
};
const RTL = ["ar", "ur"];
let lang, texts, plural;

async function setLanguage(code) {
  const res = await fetch(`/lang/${code}.json`);
  if (!res.ok) throw new Error("HTTP " + res.status);
  texts = await res.json();
  lang = code;
  plural = new Intl.PluralRules(code);
  document.documentElement.lang = code;
  document.documentElement.dir = RTL.includes(code) ? "rtl" : "ltr";
}
const preferredLanguage = () => [localStorage.lang, ...navigator.languages.map(l => l.slice(0, 2).toLowerCase())]
  .find(l => Object.hasOwn(LANGUAGES, l)) || "en";

/** The text for a key, with {placeholders} filled in. A text with plural forms is chosen by `n`. */
function t(key, args = {}) {
  let v = texts[key];
  if (typeof v === "object") v = v[plural.select(args.n)] ?? v.other;
  // The isolation marks keep Latin names from scrambling right-to-left sentences.
  return v?.replace(/\{(\w+)\}/g, (_, k) => document.dir === "rtl" ? `\u2068${args[k]}\u2069` : args[k]);
}
const $ = id => document.getElementById(id);
const main = $("main"), dialog = $("dialog");

/** Builds an element. Text is always set as text, never parsed as HTML. */
function h(tag, props = {}, ...children) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (v === undefined || v === null || v === false) continue;
    if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
    else if (k in e && k !== "list") e[k] = v;
    else e.setAttribute(k, v);
  }
  e.append(...children.flat().filter(c => c !== null && c !== undefined && c !== false));
  return e;
}
const button = (label, onclick, cls = "") => h("button", { type: "button", className: cls, onclick: () => run(onclick) }, label);
const table = (heads, rows) => h("div", { className: "card scroll" }, h("table", {},
  h("thead", {}, h("tr", {}, heads.map(x => h("th", {}, x)))), h("tbody", {}, rows)));

async function api(method, path, body) {
  let res;
  try {
    res = await fetch("/api/admin" + path, {
      method, headers: { "X-FreeMDM": "1", ...(body && { "Content-Type": "application/json" }) }, body: body && JSON.stringify(body),
    });
  } catch { throw new Error(t("e_network")); }
  return result(res.status, await res.text());
}
function result(status, text) {
  if (status === 204) return null;
  let data = {};
  try { data = JSON.parse(text); } catch { /* not our error format */ }
  if (status === 401) { showLogin(); throw null; }
  if (status >= 400) throw new Error(t("e_" + data.error) || data.message || "HTTP " + status);
  return data;
}

let toastTimer;
function toast(text) {
  $("toast").textContent = text;
  $("toast").classList.add("show");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => $("toast").classList.remove("show"), 5000);
}
/** Runs an action and shows its error; a null error was already handled. */
async function run(fn) {
  try { return await fn(); } catch (e) { if (e) toast(e.message); }
}

const size = b => b >= 1e9 ? (b / 1e9).toFixed(1) + " GB" : b >= 1e6 ? (b / 1e6).toFixed(1) + " MB" : Math.ceil(b / 1e3) + " KB";
const date = s => new Date(s * 1000).toLocaleString(lang + "-u-nu-latn", { dateStyle: "medium", timeStyle: "short" });
function ago(s) {
  const d = Math.max(0, Date.now() / 1000 - s);
  if (d < 60) return t("now");
  const f = new Intl.RelativeTimeFormat(lang + "-u-nu-latn");
  return d < 3600 ? f.format(-Math.floor(d / 60), "minute") : d < 86400 ? f.format(-Math.floor(d / 3600), "hour") : f.format(-Math.floor(d / 86400), "day");
}
const online = d => h("span", { className: "status " + (d.online ? "ok" : "muted") }, d.online ? t("online") : t("offline"));
const OPEN = ["pending", "downloading", "awaiting_user", "installing"];
const jobStatus = j => [
  h("span", { className: "status " + ({ installed: "ok", failed: "bad", cancelled: "muted" }[j.status] || "warn") }, t("s_" + j.status)),
  j.message && j.status === "failed" ? h("small", {}, j.message) : null];

// ---- dialogs ----
function openDialog(...children) {
  dialog.replaceChildren(...children.filter(Boolean));
  if (!dialog.open) dialog.showModal();
}
const closeDialog = () => dialog.close();
const actions = (...b) => h("div", { className: "actions" }, b);
function confirmDialog(text, label, action) {
  openDialog(h("p", {}, text), actions(button(t("cancel"), closeDialog, "alt"),
    button(label, async () => { await action(); closeDialog(); await render(); }, "danger")));
}

async function sendDialog(app, version) {
  const devices = await api("GET", "/devices");
  if (!devices.length) return toast(t("no_devices"));
  const details = await Promise.all(devices.map(d => api("GET", "/devices/" + d.id).catch(() => d)));
  const boxes = [];
  const submit = button(t("send"), async () => {
    const r = await api("POST", "/deploy", { versionId: version.id, deviceIds: boxes.filter(b => b.checked).map(b => +b.value) });
    closeDialog();
    toast(t("sent", { n: r.created.length }) + (r.skipped.length ? ". " + t("skipped", { n: r.skipped.length }) : ""));
    location.hash = "jobs";
  });
  const all = h("input", { type: "checkbox", onchange: () => { boxes.forEach(b => b.checked = all.checked && !b.disabled); update(); } });
  const update = () => { submit.disabled = !boxes.some(b => b.checked); };
  const rows = details.map(d => {
    const old = d.sdk < version.minSdk;
    const has = (d.packages || []).find(p => p.package === app.package);
    const box = h("input", { type: "checkbox", value: d.id, disabled: old, onchange: update });
    boxes.push(box);
    const note = old ? t("too_old") : !has ? t("has_not") : has.versionCode > version.versionCode ? t("newer") : t("has", { version: has.versionName });
    return h("label", {}, box, h("span", {}, d.name, h("small", {}, `Android ${d.android}, ${note}`)));
  });
  update();
  openDialog(h("h2", {}, t("send_title", { app: app.name, version: version.versionName })),
    h("div", { className: "list" }, h("label", {}, all, h("strong", {}, t("all"))), rows),
    actions(button(t("cancel"), closeDialog, "alt"), submit));
}

function newQrDialog() {
  const label = h("input", { maxLength: 100 });
  const uses = h("select", {}, [1, 5, 20, 100, 0].map(n => h("option", { value: n }, n ? String(n) : t("unlimited"))));
  const hours = h("select", {}, [1, 24, 168, 720].map(n => h("option", { value: n, selected: n === 24 }, n > 24 ? t("days", { n: n / 24 }) : t("hours", { n }))));
  openDialog(h("h2", {}, t("new_qr")), h("form", {
    onsubmit: e => { e.preventDefault(); run(async () => {
      const r = await api("POST", "/enroll-tokens", { label: label.value, maxUses: +uses.value, hours: +hours.value });
      await showQr(r.id);
      await render();
    }); },
  }, h("label", {}, t("uses"), uses), h("label", {}, t("validity"), hours), h("label", {}, t("label"), label),
  actions(button(t("cancel"), closeDialog, "alt"), h("button", {}, t("create")))));
}

async function showQr(id) {
  const q = await api("GET", "/enroll-tokens/" + id);
  openDialog(h("h2", {}, q.label || t("add_device")),
    q.ownerQr ? null : h("p", { className: "warn" }, t("no_agent")),
    h("p", {}, t("qr_help")), h("img", { className: "qr", src: q.qr, alt: "QR" }), h("code", {}, q.url),
    q.ownerQr ? h("details", {}, h("summary", {}, t("owner_show")), h("p", {}, t("owner_help")),
      h("img", { className: "qr", src: q.ownerQr, alt: "QR" })) : null,
    actions(button(t("close"), closeDialog)));
}

function uploadFile(file) {
  return new Promise((resolve, reject) => {
    const bar = h("progress", { max: 1, value: 0 });
    openDialog(h("h2", {}, t("uploading", { file: file.name })), bar);
    // fetch cannot report upload progress.
    const x = new XMLHttpRequest();
    x.open("POST", "/api/admin/apps/upload");
    x.setRequestHeader("X-FreeMDM", "1");
    x.upload.onprogress = e => { if (e.lengthComputable) bar.value = e.loaded / e.total; };
    x.onerror = () => reject(new Error(t("e_network")));
    x.onload = () => { try { resolve(result(x.status, x.responseText)); } catch (e) { reject(e); } };
    x.send(file);
  }).finally(closeDialog);
}
async function uploadFiles(files) {
  for (const f of files) await run(async () => { const r = await uploadFile(f); toast(t("uploaded_ok", { name: r.name, version: r.versionName })); });
  if (location.hash !== "#apps") location.hash = "apps"; else await render();
}
function pickFile() {
  const input = h("input", { type: "file", accept: ".apk", multiple: true, onchange: () => uploadFiles(input.files) });
  input.click();
}
document.addEventListener("dragover", e => e.preventDefault());
document.addEventListener("drop", e => {
  e.preventDefault();
  if (!$("header").hidden && e.dataTransfer.files.length) uploadFiles([...e.dataTransfer.files]);
});

// ---- pages ----
const pages = {
  async devices() {
    const [list, qrs] = await Promise.all([api("GET", "/devices"), api("GET", "/enroll-tokens")]);
    const bar = h("div", { className: "bar" }, h("h1", {}, t("devices")), button(t("add_device"), newQrDialog));
    const devices = list.length ? table([t("name"), t("status"), "Android", t("free"), t("battery"), ""], list.map(d => h("tr", {},
      h("td", {}, h("a", { href: "#device/" + d.id }, d.name), h("small", {}, `${d.manufacturer} ${d.model}`)),
      h("td", {}, online(d), h("small", {}, ago(d.lastSeen))),
      h("td", {}, d.android, h("small", {}, d.silent ? t("silent") : t("asks"))),
      h("td", {}, size(d.freeBytes)), h("td", {}, d.battery < 0 ? "" : d.battery + "%"),
      h("td", { className: "act" }, button(t("details"), () => { location.hash = "device/" + d.id; }, "alt")))))
      : h("div", { className: "card empty" }, h("div", {}, t("no_devices")), button(t("add_device"), newQrDialog));
    const active = qrs.filter(q => q.active);
    return [bar, devices, active.length ? [h("h2", {}, t("qr_codes")), table([t("label"), t("uses"), t("valid_until"), ""], active.map(q => h("tr", {},
      h("td", {}, q.label || "–"), h("td", {}, t(q.maxUses ? "used_of" : "used", { n: q.uses, max: q.maxUses })), h("td", {}, date(q.expiresAt)),
      h("td", { className: "act" }, button(t("show"), () => showQr(q.id), "link"),
        button(t("delete"), async () => { await api("DELETE", "/enroll-tokens/" + q.id); await render(); }, "link")))))] : null];
  },

  async device(id) {
    const d = await api("GET", "/devices/" + id);
    return [h("div", { className: "bar" }, h("h1", {}, d.name),
      button(t("rename"), () => {
        const name = h("input", { value: d.name, maxLength: 100, required: true });
        openDialog(h("form", { onsubmit: e => { e.preventDefault(); run(async () => { await api("PATCH", "/devices/" + id, { name: name.value }); closeDialog(); await render(); }); } },
          h("label", {}, t("name"), name), actions(button(t("cancel"), closeDialog, "alt"), h("button", {}, t("save")))));
      }, "alt"),
      button(t("delete"), () => confirmDialog(t("del_device", { name: d.name }), t("delete"), async () => { await api("DELETE", "/devices/" + id); location.hash = "devices"; }), "danger")),
    h("div", { className: "card" }, online(d), ` ${ago(d.lastSeen)}`,
      h("div", {}, `${d.manufacturer} ${d.model}, Android ${d.android} (API ${d.sdk})`),
      h("div", { className: "muted" }, `${d.silent ? t("silent") : t("asks")}, FreeMDM ${d.agentVersion}, ${d.ip}, ${t("free")}: ${size(d.freeBytes)}`)),
    d.jobs.length ? [h("h2", {}, t("history")), jobTable(d.jobs, false)] : null,
    h("h2", {}, t("packages")), table([t("app"), t("version")], d.packages.map(p => h("tr", {},
      h("td", {}, p.name || p.package, p.name ? h("small", {}, p.package) : null), h("td", {}, p.versionName, h("small", {}, String(p.versionCode))))))];
  },

  async apps() {
    const list = await api("GET", "/apps");
    return [h("div", { className: "bar" }, h("h1", {}, t("apps")), button(t("upload"), pickFile)),
      list.length ? null : h("div", { className: "card empty" }, h("div", {}, t("no_apps")), button(t("upload"), pickFile)),
      list.map(a => [h("div", { className: "bar" }, h("h2", {}, a.name, h("small", {}, a.package))),
        table([t("version"), t("size"), t("uploaded"), t("installed_on"), ""], a.versions.map(v => h("tr", {},
          h("td", {}, v.versionName, h("small", {}, `versionCode ${v.versionCode}, API ${v.minSdk}+`)), h("td", {}, size(v.size)),
          h("td", {}, date(v.uploadedAt)), h("td", {}, t("n_devices", { n: v.installed })),
          h("td", { className: "act" }, button(t("send"), () => sendDialog(a, v)), " ",
            button(t("delete"), () => confirmDialog(t("del_version", { app: a.name, version: v.versionName }), t("delete"), () => api("DELETE", "/versions/" + v.id)), "link")))))]),
      h("p", { className: "muted" }, t("drop"))];
  },

  async jobs() {
    const list = await api("GET", "/jobs");
    return [h("div", { className: "bar" }, h("h1", {}, t("jobs"))),
      list.length ? jobTable(list, true) : h("div", { className: "card empty" }, t("no_jobs"))];
  },

  async settings() {
    const s = await api("GET", "/settings");
    const url = h("input", { value: s.publicUrl, placeholder: s.effectiveUrl, inputMode: "url" });
    const pw = auto => h("input", { type: "password", required: true, autocomplete: auto });
    const current = pw("current-password"), next = pw("new-password");
    const form = (submit, ...c) => h("form", { className: "card", onsubmit: e => { e.preventDefault(); run(async () => { await submit(); toast(t("saved")); await render(); }); } }, ...c, h("button", {}, t("save")));
    return [h("div", { className: "bar" }, h("h1", {}, t("settings"))),
      form(() => api("PUT", "/settings", { publicUrl: url.value }), h("label", {}, t("address"), url), h("p", { className: "muted" }, t("address_help", { url: s.effectiveUrl }))),
      form(() => api("POST", "/password", { current: current.value, new: next.value }),
        h("h2", {}, t("change_password")), h("br"), h("label", {}, t("current"), current), h("label", {}, t("new_password"), next)),
      h("p", { className: "muted" }, `FreeMDM ${s.version}`)];
  },
};

const jobTable = (list, withDevice) => table([t("app"), withDevice && t("device"), t("status"), t("time"), ""].filter(x => x !== false), list.map(j => h("tr", {},
  h("td", {}, j.appName, h("small", {}, j.versionName)),
  withDevice ? h("td", {}, h("a", { href: "#device/" + j.deviceId }, j.deviceName)) : null,
  h("td", {}, jobStatus(j)), h("td", {}, ago(j.updatedAt)),
  h("td", { className: "act" }, OPEN.includes(j.status) ? button(t("cancel"), async () => { await api("POST", `/jobs/${j.id}/cancel`); await render(); }, "link") : null))));

const languageMenu = () => h("select", {
  className: "lang", ariaLabel: t("language"), onchange: e => run(async () => {
    await setLanguage(e.target.value);
    localStorage.lang = lang;
    if ($("header").hidden) loginPage(); else await render();
  }),
}, Object.entries(LANGUAGES).map(([code, name]) => h("option", { value: code, lang: code, selected: code === lang }, name)));

function chrome(page) {
  $("header").hidden = false;
  $("lang").replaceChildren(languageMenu());
  $("logout").textContent = t("logout");
  $("nav").replaceChildren(...["devices", "apps", "jobs", "settings"].map(p =>
    h("a", { href: "#" + p, "aria-current": (p === page || (p === "devices" && page === "device")) && "page" }, t(p))));
}

let generation = 0;
async function render() {
  const mine = ++generation;
  const [page, id] = (location.hash.slice(1) || "devices").split("/");
  const show = Object.hasOwn(pages, page) ? page : "devices";
  const content = await pages[show](id);
  // A slower, older answer must not replace a newer page.
  if (mine !== generation) return;
  chrome(show);
  main.className = "";
  main.replaceChildren(...content.flat(3).filter(Boolean));
}

function showLogin() {
  generation++;
  $("header").hidden = true;
  if (dialog.open) closeDialog();
  if ($("password")) return;
  loginPage();
}
function loginPage() {
  const input = h("input", { id: "password", type: "password", autocomplete: "current-password", required: true });
  main.className = "narrow";
  main.replaceChildren(h("form", { className: "card", onsubmit: e => { e.preventDefault(); run(async () => { await api("POST", "/login", { password: input.value }); await render(); }); } },
    h("div", { className: "bar" }, h("h1", {}, "FreeMDM"), languageMenu()), h("label", {}, t("password"), input), h("button", {}, t("login"))));
  input.focus();
}

$("logout").onclick = () => run(async () => { await api("POST", "/logout"); showLogin(); });
addEventListener("hashchange", () => run(render));
// Keeps the lists current, but never while someone is typing or in a dialog.
setInterval(() => {
  const page = location.hash.slice(1).split("/")[0] || "devices";
  if (!document.hidden && !$("header").hidden && !dialog.open && page !== "settings" && !document.activeElement?.matches("select")) render().catch(() => {});
}, 4000);
run(async () => {
  await setLanguage(preferredLanguage());
  await render();
});

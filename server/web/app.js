const EN = {
  devices: "Devices", apps: "Apps", jobs: "Sends", settings: "Settings", logout: "Sign out", password: "Password",
  login: "Sign in", other_lang: "Türkçe", add_device: "Add device", upload: "Upload APK", send: "Send to devices",
  name: "Name", model: "Model", version: "Version", status: "Status", last_seen: "Last seen", battery: "Battery",
  free: "Free space", online: "Online", offline: "Offline", silent: "Silent install", asks: "User confirms",
  no_devices: "No devices yet. Create a QR code and scan it with a device.",
  no_apps: "No apps yet. Upload an APK; its name and version are read from the file.",
  no_jobs: "Nothing has been sent yet.", app: "App", device: "Device", time: "Time", cancel: "Cancel", close: "Close",
  delete: "Delete", rename: "Rename", save: "Save", size: "Size", uploaded: "Uploaded", installed_on: "Installed on",
  n_devices: n => n === 1 ? "1 device" : `${n} devices`, drop: "You can also drop APK files on this page.",
  s_pending: "Waiting for device", s_downloading: "Downloading", s_awaiting_user: "Waiting for user", s_installing: "Installing",
  s_installed: "Installed", s_failed: "Failed", s_cancelled: "Cancelled", all: "Select all", choose: "Choose devices",
  send_title: (a, v) => `Send ${a} ${v}`, sent: n => n === 1 ? "Sent to 1 device" : `Sent to ${n} devices`,
  skipped: n => `${n} skipped: Android version too old`, has: v => `has ${v}`, has_not: "not installed", too_old: "Android too old",
  newer: "has a newer version, Android will refuse",
  del_version: (a, v) => `Delete ${a} ${v} from the server? Devices keep what they have installed.`,
  del_device: n => `Remove ${n}? It has to scan a new QR code to connect again.`, packages: "Installed apps", history: "History",
  new_qr: "New QR code", label: "Note (optional)", uses: "Number of devices", unlimited: "Unlimited", validity: "Valid for",
  hours: n => n === 1 ? "1 hour" : `${n} hours`, days: n => `${n} days`, create: "Create", show: "Show QR", qr_codes: "QR codes",
  used: (a, b) => b ? `${a} of ${b} used` : `${a} used`, expired: "Expired", valid_until: "Valid until",
  qr_help: "Scan with the phone camera or the FreeMDM app. The camera opens a page to install the app.",
  no_agent: "Upload the FreeMDM agent APK under Apps first. Then devices can download it through this code.",
  owner_show: "Factory-reset device: silent installs (Android 7+)",
  owner_help: "On the welcome screen of a factory-reset device, tap the same spot six times and scan this code. Works only if the device's setup wizard supports QR codes.",
  address: "Server address for devices", address_help: u => `Leave empty to detect it. Now used in QR codes: ${u}`,
  change_password: "Change password", current: "Current password", new_password: "New password (at least 8 characters)", saved: "Saved",
  uploading: f => `Uploading ${f}`, uploaded_ok: (n, v) => `${n} ${v} uploaded`, details: "Details", now: "just now",
  e_wrong_password: "Wrong password", e_signer_mismatch: "This APK is signed with a different key than the earlier versions. Android would refuse the update.",
  e_version_exists: "This versionCode already exists with different content. Increase versionCode.", e_unsigned: "The APK is not signed. Android would refuse it.",
  e_bundle: "Split APKs and bundles (XAPK, APKS) are not supported.", e_invalid_apk: "This file is not a valid APK.", e_invalid_url: "The address must look like http://192.168.1.50:8080",
  e_job_closed: "This send is already finished.", e_short_password: "The password needs at least 8 characters.", e_network: "The server cannot be reached.",
};
const TR = {
  devices: "Cihazlar", apps: "Uygulamalar", jobs: "Gönderimler", settings: "Ayarlar", logout: "Çıkış", password: "Şifre",
  login: "Giriş yap", other_lang: "English", add_device: "Cihaz ekle", upload: "APK yükle", send: "Cihaza gönder",
  name: "Ad", model: "Model", version: "Sürüm", status: "Durum", last_seen: "Son görülme", battery: "Pil",
  free: "Boş alan", online: "Çevrimiçi", offline: "Çevrimdışı", silent: "Sessiz kurulum", asks: "Kullanıcı onaylar",
  no_devices: "Henüz cihaz yok. QR kod oluşturup cihaza okutun.",
  no_apps: "Henüz uygulama yok. APK yükleyin; adı ve sürümü dosyadan okunur.",
  no_jobs: "Henüz bir şey gönderilmedi.", app: "Uygulama", device: "Cihaz", time: "Zaman", cancel: "İptal", close: "Kapat",
  delete: "Sil", rename: "Yeniden adlandır", save: "Kaydet", size: "Boyut", uploaded: "Yüklenme", installed_on: "Kurulu",
  n_devices: n => `${n} cihaz`, drop: "APK dosyalarını bu sayfaya sürükleyip bırakabilirsiniz.",
  s_pending: "Cihaz bekleniyor", s_downloading: "İndiriliyor", s_awaiting_user: "Kullanıcı onayı bekleniyor", s_installing: "Kuruluyor",
  s_installed: "Kuruldu", s_failed: "Hata", s_cancelled: "İptal edildi", all: "Tümünü seç", choose: "Cihazları seçin",
  send_title: (a, v) => `${a} ${v} gönder`, sent: n => `${n} cihaza gönderildi`,
  skipped: n => `${n} cihaz atlandı: Android sürümü eski`, has: v => `kurulu: ${v}`, has_not: "kurulu değil", too_old: "Android sürümü eski",
  newer: "daha yeni sürüm kurulu, Android reddeder",
  del_version: (a, v) => `${a} ${v} sunucudan silinsin mi? Cihazlarda kurulu olanlar kalır.`,
  del_device: n => `${n} kaldırılsın mı? Tekrar bağlanmak için yeni QR kod okutması gerekir.`, packages: "Kurulu uygulamalar", history: "Geçmiş",
  new_qr: "Yeni QR kod", label: "Not (isteğe bağlı)", uses: "Cihaz sayısı", unlimited: "Sınırsız", validity: "Geçerlilik",
  hours: n => `${n} saat`, days: n => `${n} gün`, create: "Oluştur", show: "QR göster", qr_codes: "QR kodlar",
  used: (a, b) => b ? `${a}/${b} kullanıldı` : `${a} kez kullanıldı`, expired: "Süresi doldu", valid_until: "Son geçerlilik",
  qr_help: "Telefon kamerasıyla veya FreeMDM uygulamasıyla okutun. Kamera, uygulamayı kurma sayfasını açar.",
  no_agent: "Önce Uygulamalar bölümünden FreeMDM agent APK'sını yükleyin. Cihazlar bu kodla onu indirebilir.",
  owner_show: "Sıfırlanmış cihaz: sessiz kurulum (Android 7+)",
  owner_help: "Sıfırlanmış cihazın karşılama ekranında aynı noktaya altı kez dokunup bu kodu okutun. Yalnızca kurulum sihirbazı QR destekleyen cihazlarda çalışır.",
  address: "Cihazların kullanacağı sunucu adresi", address_help: u => `Boş bırakılırsa otomatik bulunur. Şu an QR kodlarda: ${u}`,
  change_password: "Şifre değiştir", current: "Mevcut şifre", new_password: "Yeni şifre (en az 8 karakter)", saved: "Kaydedildi",
  uploading: f => `${f} yükleniyor`, uploaded_ok: (n, v) => `${n} ${v} yüklendi`, details: "Ayrıntı", now: "az önce",
  e_wrong_password: "Şifre yanlış", e_signer_mismatch: "Bu APK önceki sürümlerden farklı bir anahtarla imzalanmış. Android güncellemeyi reddeder.",
  e_version_exists: "Bu versionCode farklı içerikle zaten var. versionCode değerini artırın.", e_unsigned: "APK imzasız. Android bunu kurmaz.",
  e_bundle: "Bölünmüş APK ve paketler (XAPK, APKS) desteklenmiyor.", e_invalid_apk: "Bu dosya geçerli bir APK değil.", e_invalid_url: "Adres http://192.168.1.50:8080 gibi olmalı",
  e_job_closed: "Bu gönderim zaten bitmiş.", e_short_password: "Şifre en az 8 karakter olmalı.", e_network: "Sunucuya ulaşılamıyor.",
};

let lang = localStorage.lang || (navigator.language.startsWith("tr") ? "tr" : "en");
const t = (key, ...args) => {
  const v = (lang === "tr" ? TR : EN)[key];
  return typeof v === "function" ? v(...args) : v;
};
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
const date = s => new Date(s * 1000).toLocaleString(lang, { dateStyle: "medium", timeStyle: "short" });
function ago(s) {
  const d = Math.max(0, Date.now() / 1000 - s);
  if (d < 60) return t("now");
  const f = new Intl.RelativeTimeFormat(lang);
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
    toast(t("sent", r.created.length) + (r.skipped.length ? ". " + t("skipped", r.skipped.length) : ""));
    location.hash = "jobs";
  });
  const all = h("input", { type: "checkbox", onchange: () => { boxes.forEach(b => b.checked = all.checked && !b.disabled); update(); } });
  const update = () => { submit.disabled = !boxes.some(b => b.checked); };
  const rows = details.map(d => {
    const old = d.sdk < version.minSdk;
    const has = (d.packages || []).find(p => p.package === app.package);
    const box = h("input", { type: "checkbox", value: d.id, disabled: old, onchange: update });
    boxes.push(box);
    const note = old ? t("too_old") : !has ? t("has_not") : has.versionCode > version.versionCode ? t("newer") : t("has", has.versionName);
    return h("label", {}, box, h("span", {}, d.name, h("small", {}, `Android ${d.android}, ${note}`)));
  });
  update();
  openDialog(h("h2", {}, t("send_title", app.name, version.versionName)),
    h("div", { className: "list" }, h("label", {}, all, h("strong", {}, t("all"))), rows),
    actions(button(t("cancel"), closeDialog, "alt"), submit));
}

function newQrDialog() {
  const label = h("input", { maxLength: 100 });
  const uses = h("select", {}, [1, 5, 20, 100, 0].map(n => h("option", { value: n }, n ? String(n) : t("unlimited"))));
  const hours = h("select", {}, [1, 24, 168, 720].map(n => h("option", { value: n, selected: n === 24 }, n > 24 ? t("days", n / 24) : t("hours", n))));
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
    openDialog(h("h2", {}, t("uploading", file.name)), bar);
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
  for (const f of files) await run(async () => { const r = await uploadFile(f); toast(t("uploaded_ok", r.name, r.versionName)); });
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
      h("td", {}, q.label || "–"), h("td", {}, t("used", q.uses, q.maxUses)), h("td", {}, date(q.expiresAt)),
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
      button(t("delete"), () => confirmDialog(t("del_device", d.name), t("delete"), async () => { await api("DELETE", "/devices/" + id); location.hash = "devices"; }), "danger")),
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
          h("td", {}, date(v.uploadedAt)), h("td", {}, t("n_devices", v.installed)),
          h("td", { className: "act" }, button(t("send"), () => sendDialog(a, v)), " ",
            button(t("delete"), () => confirmDialog(t("del_version", a.name, v.versionName), t("delete"), () => api("DELETE", "/versions/" + v.id)), "link")))))]),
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
      form(() => api("PUT", "/settings", { publicUrl: url.value }), h("label", {}, t("address"), url), h("p", { className: "muted" }, t("address_help", s.effectiveUrl))),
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

function chrome(page) {
  document.documentElement.lang = lang;
  $("header").hidden = false;
  $("lang").textContent = t("other_lang");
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
  document.documentElement.lang = lang;
  const input = h("input", { id: "password", type: "password", autocomplete: "current-password", required: true });
  main.className = "narrow";
  main.replaceChildren(h("form", { className: "card", onsubmit: e => { e.preventDefault(); run(async () => { await api("POST", "/login", { password: input.value }); await render(); }); } },
    h("div", { className: "bar" }, h("h1", {}, "FreeMDM")), h("label", {}, t("password"), input), h("button", {}, t("login"))));
  input.focus();
}

$("lang").onclick = () => { localStorage.lang = lang = lang === "tr" ? "en" : "tr"; run(render); };
$("logout").onclick = () => run(async () => { await api("POST", "/logout"); showLogin(); });
addEventListener("hashchange", () => run(render));
// Keeps the lists current, but never while someone is typing or in a dialog.
setInterval(() => {
  const page = location.hash.slice(1).split("/")[0] || "devices";
  if (!document.hidden && !$("header").hidden && !dialog.open && page !== "settings") render().catch(() => {});
}, 4000);
run(render);

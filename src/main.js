const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);
const DEFAULT_VERSION = "26.1.2";
const say = (text) => ($("status").textContent = String(text));

// პარამეტრების შენახვა
function save() {
  localStorage.setItem("settings", JSON.stringify({
    username: $("username").value, version: $("version").value,
    fabric: $("fabric").checked, ram: $("ram").value, java: $("java").value,
  }));
}

const showRam = () => ($("ramOut").textContent = `${$("ram").value / 1024} GB`);

// მოდების სია (მხოლოდ Fabric-ზე)
async function refreshMods() {
  $("mods").hidden = !$("fabric").checked;
  if ($("mods").hidden || !$("version").value) return;
  const version = $("version").value;
  const names = await invoke("list_mods", { version });
  $("modList").replaceChildren(...names.map((name) => {
    const li = document.createElement("li");
    const del = document.createElement("button");
    del.textContent = "წაშლა";
    del.onclick = () => invoke("remove_mod", { version, name }).then(refreshMods, say);
    li.append(name, del);
    return li;
  }));
}

async function init() {
  const s = JSON.parse(localStorage.getItem("settings") || "{}");
  $("username").value = s.username || "";
  $("fabric").checked = !!s.fabric;
  $("java").value = s.java || "";
  if (s.ram) $("ram").value = s.ram;
  showRam();
  const versions = await invoke("list_versions");
  $("version").replaceChildren(...versions.map((v) => new Option(v.id, v.id)));
  const wanted = s.version || DEFAULT_VERSION;
  if (versions.some((v) => v.id === wanted)) $("version").value = wanted;
  await refreshMods();
}

$("ram").oninput = () => { showRam(); save(); };
$("username").oninput = $("java").oninput = save;
listen("progress", ({ payload }) => say(payload));
$("version").onchange = $("fabric").onchange = () => { save(); refreshMods().catch(say); };

$("play").onclick = async () => {
  $("play").disabled = true;
  say("მოწმდება...");
  try {
    say(await invoke("play", { settings: {
      username: $("username").value.trim(), version: $("version").value,
      fabric: $("fabric").checked, ramMb: Number($("ram").value), java: $("java").value.trim(),
    }}));
  } catch (e) { say(e); }
  $("play").disabled = false;
};

// ფაილების ჩაგდება ფანჯარაში
listen("tauri://drag-drop", ({ payload }) => {
  if (!$("fabric").checked) return say("ჯერ ჩართე Fabric");
  invoke("add_mods", { version: $("version").value, paths: payload.paths }).then(refreshMods, say);
});

init().catch(say);

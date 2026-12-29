//! Browser entry point, file chooser bridge and local-storage settings.
//!
//! The desktop build uses its own in-app file picker and local files. The web
//! build hands Open, Save As, Import GLB and reference image choices to the
//! browser: file pickers or a native file input for reading, and File System
//! Access file handles or a normal download for writing. Open and Save As
//! return browser file handles to `App`; later Save calls pass the current
//! handle back to JS and write through it. Selected files and save results
//! arrive in a small queue that `App` drains each frame. Unsaved work is copied
//! to IndexedDB so a reload can offer to restore it, and page lifecycle hooks
//! flush the document when the page becomes hidden or is about to unload.

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

const SETTINGS_KEY: &str = "simp.settings.v1";

/// A saved browser work-recovery copy loaded from IndexedDB.
#[derive(Debug)]
pub(crate) struct RecoveryCopy {
    pub(crate) name: String,
    pub(crate) timestamp: String,
    pub(crate) bytes: Vec<u8>,
    pub(crate) untitled: bool,
}

thread_local! {
    static INBOX: RefCell<Vec<WebMessage>> = const { RefCell::new(Vec::new()) };
    static RUNNER: RefCell<Option<eframe::WebRunner>> = const { RefCell::new(None) };
    static LIVE_APP: RefCell<Option<Rc<RefCell<crate::App>>>> = const { RefCell::new(None) };
    static STARTUP_RECOVERY: RefCell<Option<Result<Option<RecoveryCopy>, String>>> =
        const { RefCell::new(None) };
    static RECOVERY_FLUSH: RefCell<Option<Closure<dyn FnMut()>>> = const { RefCell::new(None) };
}

/// Which browser file operation asked for a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PickKind {
    Open,
    ImportGlb,
    ReferenceImage,
}

impl PickKind {
    fn accept(self) -> &'static str {
        match self {
            Self::Open => ".simp",
            Self::ImportGlb => ".glb",
            Self::ReferenceImage => ".png,.jpg,.jpeg",
        }
    }
}

/// One result from the browser that the app handles on a later frame.
#[derive(Debug)]
pub(crate) enum WebMessage {
    Chosen {
        kind: PickKind,
        name: String,
        bytes: Vec<u8>,
        handle: Option<JsValue>,
    },
    PickCancelled {
        kind: PickKind,
    },
    PickFailed {
        kind: PickKind,
        error: String,
    },
    Saved {
        name: String,
        handle: Option<JsValue>,
    },
    Downloaded {
        name: String,
    },
    SaveCancelled,
    SaveFailed(String),
    RecoveryStored {
        op: u32,
        name: String,
        error: Option<String>,
    },
    RecoveryCleared {
        error: Option<String>,
    },
}

#[wasm_bindgen(inline_js = r#"
const SIMP_PICKER_TYPES = [{
  description: "SIMP model",
  accept: { "application/octet-stream": [".simp"] },
}];

async function writeHandle(handle, data, fallbackName) {
  let writable = null;
  try {
    writable = await handle.createWritable();
    await writable.write(data);
    await writable.close();
    return { status: "saved", name: handle.name || fallbackName, handle };
  } catch (error) {
    if (writable) {
      try {
        await writable.abort();
      } catch (ignored) {}
    }
    return { status: "error", error: String(error) };
  }
}

export async function simp_pick_file(accept, want_handle) {
  if (want_handle && typeof window.showOpenFilePicker === "function") {
    let handle = null;
    try {
      const handles = await window.showOpenFilePicker({
        multiple: false,
        types: SIMP_PICKER_TYPES,
      });
      handle = handles && handles[0];
    } catch (error) {
      if (error && error.name === "AbortError") return null;
    }
    if (handle) {
      try {
        const file = await handle.getFile();
        const buffer = await file.arrayBuffer();
        return {
          name: file.name || handle.name || "file",
          bytes: new Uint8Array(buffer),
          handle,
        };
      } catch (error) {
        return { error: String(error) };
      }
    }
  }
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = accept;
    input.style.position = "fixed";
    input.style.left = "-10000px";
    input.style.top = "0";
    document.body.appendChild(input);
    let settled = false;
    const finish = (value) => {
      if (settled) return;
      settled = true;
      input.remove();
      resolve(value);
    };
    input.addEventListener("change", async () => {
      const file = input.files && input.files[0];
      if (!file) {
        finish(null);
        return;
      }
      try {
        const buffer = await file.arrayBuffer();
        finish({ name: file.name, bytes: new Uint8Array(buffer) });
      } catch (error) {
        finish({ error: String(error) });
      }
    }, { once: true });
    input.addEventListener("cancel", () => finish(null), { once: true });
    input.click();
  });
}

export async function simp_save_file(name, bytes, choose, handle) {
  // Copy the view into JS memory now: the Rust caller may reuse its buffer
  // while this function waits for the save dialog.
  const data = new Uint8Array(bytes);
  if (!choose && handle) {
    return await writeHandle(handle, data, name);
  }
  if (choose && typeof window.showSaveFilePicker === "function") {
    let picked = null;
    try {
      picked = await window.showSaveFilePicker({
        suggestedName: name,
        types: SIMP_PICKER_TYPES,
      });
    } catch (error) {
      if (error && error.name === "AbortError") {
        return { status: "cancelled", name };
      }
    }
    if (picked) {
      return await writeHandle(picked, data, name);
    }
  }
  const blob = new Blob([data], { type: "application/octet-stream" });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.style.display = "none";
  document.body.appendChild(link);
  link.click();
  link.remove();
  setTimeout(() => URL.revokeObjectURL(url), 10000);
  return { status: "downloaded", name };
}

export function simp_load_storage(key) {
  try {
    return window.localStorage.getItem(key);
  } catch (error) {
    return null;
  }
}

export function simp_store_storage(key, value) {
  try {
    window.localStorage.setItem(key, value);
    return true;
  } catch (error) {
    return false;
  }
}

const RECOVERY_DB_NAME = "simp";
const RECOVERY_DB_VERSION = 1;
const RECOVERY_STORE = "recovery";
const RECOVERY_RECORD_KEY = "current";
const LEGACY_RECOVERY_KEY = "simp.recovery.v1";

let recoveryDbPromise = null;
let recoveryDb = null;
let recoveryQueue = Promise.resolve();
let recoveryFlushCallback = null;
let recoveryFlushInstalled = false;
let latestRecoveryOp = 0;

function requestRecoveryFlush() {
  if (typeof recoveryFlushCallback !== "function") return;
  try {
    recoveryFlushCallback();
  } catch (error) {
    console.error("SIMP recovery flush failed:", error);
  }
}

export function simp_install_recovery_flush(callback) {
  recoveryFlushCallback = callback;
  if (recoveryFlushInstalled) return;
  recoveryFlushInstalled = true;
  document.addEventListener("visibilitychange", () => {
    if (document.hidden || document.visibilityState === "hidden") {
      requestRecoveryFlush();
    }
  });
  window.addEventListener("pagehide", requestRecoveryFlush);
  window.addEventListener("beforeunload", requestRecoveryFlush);
}

function enqueueRecovery(task) {
  const result = recoveryQueue.then(task, task);
  recoveryQueue = result.then(() => undefined, () => undefined);
  return result;
}

function openRecoveryDb() {
  if (recoveryDbPromise) return recoveryDbPromise;
  const promise = new Promise((resolve, reject) => {
    if (!window.indexedDB) {
      reject(new Error("IndexedDB is not available"));
      return;
    }
    let request;
    try {
      request = window.indexedDB.open(RECOVERY_DB_NAME, RECOVERY_DB_VERSION);
    } catch (error) {
      reject(error);
      return;
    }
    request.onupgradeneeded = () => {
      const db = request.result;
      if (!db.objectStoreNames.contains(RECOVERY_STORE)) {
        db.createObjectStore(RECOVERY_STORE);
      }
    };
    request.onsuccess = () => {
      const db = request.result;
      if (recoveryDbPromise !== promise) {
        db.close();
        return;
      }
      recoveryDb = db;
      const forget = () => {
        if (recoveryDb === db) recoveryDb = null;
        if (recoveryDbPromise === promise) recoveryDbPromise = null;
      };
      db.onversionchange = () => {
        db.close();
        forget();
      };
      db.onclose = forget;
      resolve(db);
    };
    request.onerror = () =>
      reject(request.error || new Error("could not open the recovery database"));
    request.onblocked = () => reject(new Error("the recovery database is blocked"));
  });
  recoveryDbPromise = promise;
  promise.catch(() => {
    if (recoveryDbPromise === promise) recoveryDbPromise = null;
  });
  return promise;
}

async function withRecoveryStore(mode, action, token) {
  // Use the open connection without an await first so an urgent unload
  // store starts its transaction synchronously inside the page event.
  const db = recoveryDb || (await openRecoveryDb());
  if (token !== undefined && token < latestRecoveryOp) return undefined;
  return new Promise((resolve, reject) => {
    let transaction;
    try {
      transaction = db.transaction(RECOVERY_STORE, mode);
    } catch (error) {
      // The cached connection may be stale; let the next operation reopen it.
      recoveryDb = null;
      recoveryDbPromise = null;
      reject(error);
      return;
    }
    const store = transaction.objectStore(RECOVERY_STORE);
    let request;
    try {
      request = action(store);
    } catch (error) {
      reject(error);
      return;
    }
    let result;
    request.onsuccess = () => {
      result = request.result;
    };
    transaction.oncomplete = () => resolve(result);
    transaction.onerror = () =>
      reject(transaction.error || request.error || new Error("the recovery store failed"));
    transaction.onabort = () =>
      reject(transaction.error || new Error("the recovery transaction was aborted"));
  });
}

function base64ToBytes(text) {
  const binary = atob(text);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) {
    bytes[i] = binary.charCodeAt(i);
  }
  return bytes;
}

function recoveryBytes(value) {
  if (value instanceof Uint8Array) return value;
  if (value instanceof ArrayBuffer) return new Uint8Array(value);
  if (ArrayBuffer.isView(value)) {
    return new Uint8Array(value.buffer, value.byteOffset, value.byteLength);
  }
  return null;
}

function normalizeRecoveryRecord(record) {
  if (!record || typeof record !== "object" || typeof record.name !== "string") {
    return null;
  }
  const bytes = recoveryBytes(record.bytes);
  if (!bytes || bytes.length === 0) return null;
  return {
    name: record.name || "untitled.simp",
    timestamp: typeof record.timestamp === "string" ? record.timestamp : "",
    untitled: record.untitled === true,
    bytes,
  };
}

function clearLegacyRecovery() {
  try {
    window.localStorage.removeItem(LEGACY_RECOVERY_KEY);
  } catch (error) {}
}

function readLegacyRecovery() {
  let raw = null;
  try {
    raw = window.localStorage.getItem(LEGACY_RECOVERY_KEY);
  } catch (error) {
    return null;
  }
  if (!raw) return null;
  try {
    const record = JSON.parse(raw);
    if (!record || typeof record.name !== "string" || typeof record.bytes !== "string") {
      clearLegacyRecovery();
      return null;
    }
    const bytes = base64ToBytes(record.bytes);
    if (bytes.length === 0) {
      clearLegacyRecovery();
      return null;
    }
    return {
      name: record.name || "untitled.simp",
      timestamp: typeof record.timestamp === "string" ? record.timestamp : "",
      untitled: record.untitled === true,
      bytes,
    };
  } catch (error) {
    clearLegacyRecovery();
    return null;
  }
}

async function putRecovery(record, token) {
  await withRecoveryStore(
    "readwrite",
    (store) => store.put(record, RECOVERY_RECORD_KEY),
    token
  );
}

async function deleteRecovery(token) {
  await withRecoveryStore(
    "readwrite",
    (store) => store.delete(RECOVERY_RECORD_KEY),
    token
  );
}

export function simp_store_recovery(name, bytes, untitled, urgent) {
  const data = new Uint8Array(bytes);
  const fallbackName = String(name || "untitled.simp");
  const isUntitled = !!untitled;
  const immediate = !!urgent;
  const token = ++latestRecoveryOp;
  const write = async () => {
    const record = {
      name: fallbackName,
      timestamp: new Date().toISOString().replace("T", " ").slice(0, 19) + " UTC",
      untitled: isUntitled,
      bytes: data,
    };
    if (token < latestRecoveryOp) return { ok: true };
    try {
      await putRecovery(record, token);
      if (token >= latestRecoveryOp) clearLegacyRecovery();
      return { ok: true };
    } catch (error) {
      return { error: String(error) };
    }
  };
  if (immediate) return write();
  return enqueueRecovery(write);
}

export function simp_load_recovery() {
  return enqueueRecovery(async () => {
    let dbError = null;
    try {
      const raw = await withRecoveryStore("readonly", (store) =>
        store.get(RECOVERY_RECORD_KEY)
      );
      if (raw !== undefined) {
        const record = normalizeRecoveryRecord(raw);
        if (record) {
          const legacy = readLegacyRecovery();
          if (legacy && (!record.timestamp || legacy.timestamp > record.timestamp)) {
            try {
              await putRecovery(legacy);
              clearLegacyRecovery();
            } catch (error) {}
            return legacy;
          }
          clearLegacyRecovery();
          return record;
        }
        try {
          await deleteRecovery();
        } catch (error) {
          dbError = String(error);
        }
      }
    } catch (error) {
      dbError = String(error);
    }
    const legacy = readLegacyRecovery();
    if (legacy) {
      if (dbError === null) {
        try {
          await putRecovery(legacy);
          clearLegacyRecovery();
        } catch (error) {
          dbError = String(error);
        }
      }
      return legacy;
    }
    if (dbError !== null) return { error: dbError };
    return null;
  });
}

export function simp_clear_recovery() {
  const token = ++latestRecoveryOp;
  return enqueueRecovery(async () => {
    let dbError = null;
    try {
      await deleteRecovery(token);
    } catch (error) {
      dbError = String(error);
    }
    clearLegacyRecovery();
    return dbError === null ? { ok: true } : { error: dbError };
  });
}
"#)]
extern "C" {
    #[wasm_bindgen(catch, js_name = simp_pick_file)]
    fn pick_file_promise(accept: &str, want_handle: bool) -> Result<js_sys::Promise, JsValue>;

    #[wasm_bindgen(catch, js_name = simp_save_file)]
    fn save_file_promise(
        name: &str,
        bytes: &[u8],
        choose: bool,
        handle: JsValue,
    ) -> Result<js_sys::Promise, JsValue>;

    #[wasm_bindgen(js_name = simp_load_storage)]
    fn load_storage(key: &str) -> Option<String>;

    #[wasm_bindgen(js_name = simp_store_storage)]
    fn store_storage(key: &str, value: &str) -> bool;

    #[wasm_bindgen(catch, js_name = simp_load_recovery)]
    fn load_recovery_promise() -> Result<js_sys::Promise, JsValue>;

    #[wasm_bindgen(catch, js_name = simp_store_recovery)]
    fn store_recovery_promise(
        name: &str,
        bytes: &[u8],
        untitled: bool,
        urgent: bool,
    ) -> Result<js_sys::Promise, JsValue>;

    #[wasm_bindgen(catch, js_name = simp_clear_recovery)]
    fn clear_recovery_promise() -> Result<js_sys::Promise, JsValue>;

    #[wasm_bindgen(js_name = simp_install_recovery_flush)]
    fn install_recovery_flush_hook(callback: &js_sys::Function);
}

/// Cancel a live pointer edit from the browser pointercancel/touchcancel
/// bridge. The page may be unfocused when the browser interrupts a touch, so
/// this does not go through a keyboard Escape event.
pub(crate) fn pointer_cancel() {
    let app = LIVE_APP.with(|slot| slot.borrow().clone());
    if let Some(app) = app {
        app.borrow_mut().cancel_browser_pointer_interruption();
    }
}

/// Wrapper that lets the page-hidden hook reach the live `App` for an
/// immediate recovery flush.
struct BrowserApp(std::rc::Rc<RefCell<crate::App>>);

impl eframe::App for BrowserApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let mut app = self.0.borrow_mut();
        eframe::App::ui(&mut *app, ui, frame);
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        let mut app = self.0.borrow_mut();
        eframe::App::raw_input_hook(&mut *app, ctx, input);
    }
}

fn install_recovery_flush(app: &std::rc::Rc<RefCell<crate::App>>) {
    let shared = std::rc::Rc::clone(app);
    let closure = Closure::<dyn FnMut()>::new(move || {
        shared.borrow_mut().flush_web_recovery();
    });
    install_recovery_flush_hook(closure.as_ref().unchecked_ref());
    RECOVERY_FLUSH.with(|slot| {
        *slot.borrow_mut() = Some(closure);
    });
}

/// Start the editor in the page's `#simp-canvas` element.
pub(crate) async fn start() -> Result<(), JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("the page has no window"))?;
    let document = window
        .document()
        .ok_or_else(|| JsValue::from_str("the page has no document"))?;
    let element = document
        .get_element_by_id("simp-canvas")
        .ok_or_else(|| JsValue::from_str("the page has no #simp-canvas element"))?;
    let canvas: web_sys::HtmlCanvasElement = element
        .dyn_into()
        .map_err(|_| JsValue::from_str("#simp-canvas is not a canvas"))?;
    let startup_recovery = load_recovery().await;
    STARTUP_RECOVERY.with(|slot| {
        *slot.borrow_mut() = Some(startup_recovery);
    });
    let runner = eframe::WebRunner::new();
    RUNNER.with(|slot| {
        *slot.borrow_mut() = Some(runner.clone());
    });
    runner
        .start(
            canvas,
            eframe::WebOptions::default(),
            Box::new(|cc| {
                let app = Rc::new(RefCell::new(crate::App::new(cc, crate::Args::default())));
                LIVE_APP.with(|slot| *slot.borrow_mut() = Some(Rc::clone(&app)));
                install_recovery_flush(&app);
                Ok(Box::new(BrowserApp(app)))
            }),
        )
        .await?;
    Ok(())
}

/// Open the browser file chooser for `kind`.
pub(crate) fn pick_file(kind: PickKind) {
    let want_handle = kind == PickKind::Open;
    let promise = match pick_file_promise(kind.accept(), want_handle) {
        Ok(promise) => promise,
        Err(error) => {
            push(WebMessage::PickFailed {
                kind,
                error: format!("could not open the file chooser: {}", js_text(&error)),
            });
            return;
        }
    };
    wasm_bindgen_futures::spawn_local(async move {
        match JsFuture::from(promise).await {
            Ok(value) if value.is_null() || value.is_undefined() => {
                push(WebMessage::PickCancelled { kind });
            }
            Ok(value) => {
                let field =
                    |name: &str| js_sys::Reflect::get(&value, &JsValue::from_str(name)).ok();
                if let Some(error) = field("error")
                    .and_then(|value| value.as_string())
                    .filter(|error| !error.is_empty())
                {
                    push(WebMessage::PickFailed { kind, error });
                    return;
                }
                let file_name = field("name")
                    .and_then(|value| value.as_string())
                    .unwrap_or_else(|| "file".to_string());
                let bytes = match field("bytes") {
                    Some(bytes) if !bytes.is_null() && !bytes.is_undefined() => {
                        js_sys::Uint8Array::new(&bytes).to_vec()
                    }
                    _ => Vec::new(),
                };
                let handle = if want_handle {
                    field("handle").filter(|handle| !handle.is_null() && !handle.is_undefined())
                } else {
                    None
                };
                push(WebMessage::Chosen {
                    kind,
                    name: file_name,
                    bytes,
                    handle,
                });
            }
            Err(error) => push(WebMessage::PickFailed {
                kind,
                error: format!("could not read the chosen file: {}", js_text(&error)),
            }),
        }
    });
}

/// Save `bytes` as `name` in the browser. With `choose`, use the browser save
/// dialog when it exists; without `choose`, write through `handle` when
/// present. Fall back to a download when no file handle exists.
pub(crate) fn save_file(name: &str, bytes: Vec<u8>, choose: bool, handle: Option<&JsValue>) {
    let suggested = name.to_string();
    let handle = handle.cloned().unwrap_or(JsValue::UNDEFINED);
    let promise = match save_file_promise(&suggested, &bytes, choose, handle) {
        Ok(promise) => promise,
        Err(error) => {
            push(WebMessage::SaveFailed(format!(
                "could not start the save: {}",
                js_text(&error)
            )));
            return;
        }
    };
    wasm_bindgen_futures::spawn_local(async move {
        match JsFuture::from(promise).await {
            Ok(value) => {
                let field =
                    |name: &str| js_sys::Reflect::get(&value, &JsValue::from_str(name)).ok();
                let status = field("status")
                    .and_then(|value| value.as_string())
                    .unwrap_or_default();
                let saved_name = field("name")
                    .and_then(|value| value.as_string())
                    .unwrap_or(suggested);
                match status.as_str() {
                    "saved" => {
                        let handle = field("handle")
                            .filter(|handle| !handle.is_null() && !handle.is_undefined());
                        push(WebMessage::Saved {
                            name: saved_name,
                            handle,
                        });
                    }
                    "downloaded" => push(WebMessage::Downloaded { name: saved_name }),
                    "cancelled" => push(WebMessage::SaveCancelled),
                    _ => {
                        let error = field("error")
                            .and_then(|value| value.as_string())
                            .unwrap_or_else(|| "the browser could not save the file".to_string());
                        push(WebMessage::SaveFailed(error));
                    }
                }
            }
            Err(error) => push(WebMessage::SaveFailed(format!(
                "could not save the file: {}",
                js_text(&error)
            ))),
        }
    });
}

/// Read the saved settings text from browser local storage.
pub(crate) fn load_settings_text() -> Option<String> {
    load_storage(SETTINGS_KEY)
}

/// Write the settings text to browser local storage.
pub(crate) fn store_settings_text(text: &str) -> Result<(), String> {
    if store_storage(SETTINGS_KEY, text) {
        Ok(())
    } else {
        Err("browser storage is not available".to_string())
    }
}

/// Take the recovery copy loaded while the browser demo was starting.
pub(crate) fn take_startup_recovery() -> Result<Option<RecoveryCopy>, String> {
    STARTUP_RECOVERY.with(|slot| slot.borrow_mut().take().unwrap_or(Ok(None)))
}

/// Read the stored recovery copy from IndexedDB, migrating an old localStorage
/// copy when present.
pub(crate) async fn load_recovery() -> Result<Option<RecoveryCopy>, String> {
    let promise = load_recovery_promise().map_err(|error| js_text(&error))?;
    let value = JsFuture::from(promise)
        .await
        .map_err(|error| js_text(&error))?;
    if value.is_null() || value.is_undefined() {
        return Ok(None);
    }
    if let Some(error) = js_error(&value) {
        return Err(error);
    }
    let get = |name: &str| js_sys::Reflect::get(&value, &JsValue::from_str(name)).ok();
    let name = get("name")
        .and_then(|name| name.as_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "untitled.simp".to_string());
    let timestamp = get("timestamp")
        .and_then(|timestamp| timestamp.as_string())
        .filter(|timestamp| !timestamp.is_empty())
        .unwrap_or_else(|| "unknown time".to_string());
    let untitled = get("untitled")
        .and_then(|untitled| untitled.as_bool())
        .unwrap_or(false);
    let Some(bytes) = get("bytes")
        .filter(|bytes| !bytes.is_null() && !bytes.is_undefined())
        .map(|bytes| js_sys::Uint8Array::new(&bytes).to_vec())
    else {
        return Ok(None);
    };
    if bytes.is_empty() {
        return Ok(None);
    }
    Ok(Some(RecoveryCopy {
        name,
        timestamp,
        bytes,
        untitled,
    }))
}

/// Store a recovery copy of unsaved work in browser IndexedDB. An urgent
/// store starts at once instead of waiting behind older queued work.
pub(crate) fn store_recovery(name: &str, bytes: &[u8], untitled: bool, op: u32, urgent: bool) {
    let name = name.to_string();
    let promise = match store_recovery_promise(&name, bytes, untitled, urgent) {
        Ok(promise) => promise,
        Err(error) => {
            push(WebMessage::RecoveryStored {
                op,
                name,
                error: Some(js_text(&error)),
            });
            return;
        }
    };
    wasm_bindgen_futures::spawn_local(async move {
        let error = match JsFuture::from(promise).await {
            Ok(value) => js_error(&value),
            Err(error) => Some(js_text(&error)),
        };
        push(WebMessage::RecoveryStored { op, name, error });
    });
}

/// Remove the stored recovery copy from browser IndexedDB.
pub(crate) fn clear_recovery() {
    let promise = match clear_recovery_promise() {
        Ok(promise) => promise,
        Err(error) => {
            push(WebMessage::RecoveryCleared {
                error: Some(js_text(&error)),
            });
            return;
        }
    };
    wasm_bindgen_futures::spawn_local(async move {
        let error = match JsFuture::from(promise).await {
            Ok(value) => js_error(&value),
            Err(error) => Some(js_text(&error)),
        };
        push(WebMessage::RecoveryCleared { error });
    });
}

/// Take every browser result that arrived since the last frame.
pub(crate) fn take_messages() -> Vec<WebMessage> {
    INBOX.with(|inbox| std::mem::take(&mut *inbox.borrow_mut()))
}

fn push(message: WebMessage) {
    INBOX.with(|inbox| inbox.borrow_mut().push(message));
}

fn js_error(value: &JsValue) -> Option<String> {
    js_sys::Reflect::get(value, &JsValue::from_str("error"))
        .ok()
        .and_then(|error| error.as_string())
        .filter(|error| !error.is_empty())
}

fn js_text(value: &JsValue) -> String {
    if let Some(message) = value.as_string().or_else(|| {
        js_sys::Reflect::get(value, &JsValue::from_str("message"))
            .ok()?
            .as_string()
    }) {
        return message;
    }
    format!("{value:?}")
}

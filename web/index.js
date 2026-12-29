import init, { simp_pointer_cancel, simp_start } from "./pkg/simp_app.js";

const canvas = document.getElementById("simp-canvas");
const loading = document.getElementById("loading");
const loadingText = document.getElementById("loading-text");
const loadingError = document.getElementById("loading-error");

// Eframe handles touchcancel but not pointercancel. Track the primary pointer
// so an interrupted touch or pen drag (a system gesture, call, or window
// switch) cancels any live pointer edit and releases egui's pointer state.
let activePointer = null;
let lastTouch = null;

function cancelActivePointer(sendTouchCancel) {
  const active = activePointer;
  if (!active || !canvas) return;
  activePointer = null;
  lastTouch = null;
  simp_pointer_cancel();
  if (sendTouchCancel && active.pointerType === "touch") {
    try {
      const touch = new Touch({
        identifier: active.touchId ?? 1,
        target: canvas,
        clientX: active.x,
        clientY: active.y,
      });
      canvas.dispatchEvent(
        new TouchEvent("touchcancel", {
          bubbles: true,
          cancelable: true,
          touches: [],
          targetTouches: [],
          changedTouches: [touch],
        })
      );
    } catch (_) {
      // Older browsers may lack the Touch constructor; pointerup still ends
      // the drag and removes the pointer state.
    }
  }
  canvas.dispatchEvent(
    new PointerEvent("pointerup", {
      bubbles: true,
      cancelable: true,
      pointerId: active.id,
      pointerType: active.pointerType,
      isPrimary: true,
      button: 0,
      buttons: 0,
      clientX: active.x,
      clientY: active.y,
    })
  );
}

window.addEventListener(
  "pointerdown",
  (event) => {
    if (event.isPrimary === false) return;
    activePointer = {
      id: event.pointerId,
      pointerType: event.pointerType || "mouse",
      touchId: event.pointerType === "touch" && lastTouch ? lastTouch.id : null,
      x: event.clientX,
      y: event.clientY,
    };
  },
  true
);
window.addEventListener(
  "pointermove",
  (event) => {
    if (!activePointer || event.pointerId !== activePointer.id) return;
    activePointer.x = event.clientX;
    activePointer.y = event.clientY;
  },
  true
);
window.addEventListener(
  "pointerup",
  (event) => {
    if (activePointer && event.pointerId === activePointer.id) {
      activePointer = null;
      lastTouch = null;
    }
  },
  true
);
window.addEventListener(
  "pointercancel",
  (event) => {
    if (!activePointer || event.pointerId !== activePointer.id) return;
    cancelActivePointer(true);
  },
  true
);
window.addEventListener(
  "touchstart",
  (event) => {
    const touch = event.changedTouches && event.changedTouches[0];
    if (!touch) return;
    lastTouch = { id: touch.identifier };
    if (
      activePointer &&
      activePointer.pointerType === "touch" &&
      activePointer.touchId === null
    ) {
      activePointer.touchId = touch.identifier;
    }
  },
  true
);
window.addEventListener(
  "touchend",
  (event) => {
    if (!event.touches || event.touches.length === 0) {
      lastTouch = null;
    }
  },
  true
);
window.addEventListener(
  "touchcancel",
  (event) => {
    if (!activePointer || activePointer.pointerType !== "touch") return;
    const changed = event.changedTouches;
    if (
      changed &&
      changed.length > 0 &&
      activePointer.touchId !== null &&
      !Array.from(changed).some((touch) => touch.identifier === activePointer.touchId)
    ) {
      return;
    }
    cancelActivePointer(false);
    event.preventDefault();
  },
  true
);

function errorText(error) {
  if (typeof error === "string") return error;
  if (error && typeof error.message === "string") return error.message;
  return String(error);
}

function showError(error) {
  console.error("SIMP failed to start:", error);
  loading.hidden = false;
  loadingText.hidden = true;
  loadingError.hidden = false;
  loadingError.textContent =
    "The editor could not start: " + errorText(error) +
    "\n\nCheck that this browser supports WebGPU or WebGL 2, and that the page is served over HTTP (not opened as a local file).";
}

async function boot() {
  if (typeof WebAssembly !== "object") {
    throw new Error("this browser does not support WebAssembly");
  }
  await init();
  await simp_start();
  loading.hidden = true;
  if (canvas) {
    canvas.focus({ preventScroll: true });
  }
}

boot().catch(showError);

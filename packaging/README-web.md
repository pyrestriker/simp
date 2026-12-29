# SIMP browser demo

This is a browser demo. It runs the shared SIMP editor code compiled to
WebAssembly, with the same document model, editing tools, renderer, right-panel
layout and panels as the desktop Release version. Some features are only in
that Release version: the full generator set, model and hair-card export, the
native xatlas UV unwrap, and the desktop file picker, folder memory and
backups. The demo keeps the entry points that exist in the editor UI (the
Generator controls, the command bar export commands and Paint's Auto unwrap
button) and marks them with notes; the browser replacements for the desktop file flow are
under Files below. Files are opened and
saved by the browser's own file dialogs and downloads, not by the desktop
in-app file picker. Unsaved work is copied periodically to browser storage so
it can be restored after a reload.

## Build

From the repository root:

```sh
./packaging/build-web.sh
```

The script needs the `wasm32-unknown-unknown` Rust target, the
`wasm-bindgen-cli` crate version pinned in `Cargo.lock` (0.2.130), and
`python3`. It installs the CLI into `target/web-tools` when it is missing,
builds the release WebAssembly module, writes the static site to `dist/web/`
and checks the deployment manifest and output.

The output is:

```text
dist/web/
  index.html
  style.css
  index.js
  _headers
  README.md
  pkg/simp_app.js
  pkg/simp_app_bg.wasm
  pkg/snippets/
```

Keep the `pkg/snippets/` folder with the other `pkg` files; `simp_app.js`
imports the inline JavaScript bridge from it.

## Run

Serve the folder over HTTP; opening `index.html` from a `file://` URL does
not work because browsers block WebAssembly and module loading there.

```sh
python3 -m http.server 8080 --bind 127.0.0.1 --directory dist/web
```

Open `http://127.0.0.1:8080/` in a browser with WebGPU or WebGL 2. If startup
fails, the page shows the reason; check that the browser supports WebGPU or
WebGL 2 and that the server sends `.wasm` files as `application/wasm`.

## Deploy

`freebuff-site.json` at the project root supplies the Freebuff Sites manifest
for this project. Its static-asset worker is `packaging/web-worker.js`. These
files let the Publish option appear for this project and serve `dist/web/`.
Build the site first so `dist/web/` is current:

```sh
./packaging/build-web.sh
```

The build writes `_headers` for no-cache revalidation, `nosniff` and no
referrer, then runs `packaging/check-web-deploy.py`. The checker verifies the
strict manifest, the worker module, the public files and the site limits. Run
it by hand after web changes with:

```sh
python3 packaging/check-web-deploy.py
```

Run the checker's tests with `python3 packaging/test_check_web_deploy.py`.

After a publish, check the live Preview against the local build:

```sh
python3 packaging/check-web-live.py
```

The default URL is https://simp-browser-demo-qc2cik-preview.freebuff.site;
pass `--url URL` to check another deployment and `--dist DIR` for another
build folder. The checker verifies that every served file in `dist/web`
(everything except the `_headers` config) matches the live Preview byte for
byte, that `/pkg/simp_app_bg.wasm` has MIME type `application/wasm` with the
same byte size and SHA-256 hash, and that the `web/_headers` values are on
every response. Freebuff adds Cloudflare's analytics script to live HTML, so
the HTML check ignores only that injected script and fails on any other
change. Run its tests with `python3 packaging/test_check_web_live.py`.

For Freebuff, press Publish and choose Preview or Production. Freebuff deploys
the existing `dist/web/` build output; it does not run the Rust build. Other
static hosts can serve or upload the same `dist/web/` folder; its relative
paths need no base URL. The host must send `.wasm` files as
`application/wasm`. Keep `freebuff-sites-build/` out of the project changes;
it is ignored.

## Smoke test

After building `dist/web/`, run the repeatable browser smoke test from the
repository root:

```sh
./packaging/smoke-web.py
```

The script needs `python3`, `firefox` and `Xvfb`. It serves `dist/web/` on a
private `127.0.0.1` port, starts its own Xvfb display and temporary Firefox
profile, and drives Firefox through Marionette. It checks Open with a file
handle, Save overwriting the open handle, Save As switching the handle,
cancelled Save As/Open and failed Open/read keeping the old handle, failed Save
and Save As writes aborting and keeping it for retry, edit and Open during a
slow save, rejecting Open/Save pickers falling back to the file input or a
download, the hidden file input Open and Save/Save As download fallback with
the picker APIs removed, the Settings-menu "Icons only for selection buttons"
checkbox (saved as settings version 2) surviving a reload, the page's
browser-demo and Release-version note, the Generator category and type menus
choosing a missing `shell` kind and focusing the Generator panel, browser
Random and Auto random seed adding shapes beside the cube and repeating the
visible seed, Fish and Octopus generating and adding shapes beside the cube,
and browser demo notes: a missing Generator kind keeps the cube,
command bar `io.export` leaves files, pickers and the cube untouched, choosing
Pixel paint in the first-open paint mode chooser, then Paint Auto unwrap saves
a box-projection painted ZIP; UV Editor Brush and Fill paint and save a base
layer, and undo clears the brush stroke from the saved layer. It checks the fixed Delete key: saved settings (written by the check
itself) keep `model.cloth` C and `model.hair` H with no `model.delete` entry,
the Settings modal shows the plain `Del` row and its hint, clicking `Del`
opens no picker, and the Del key removes one selected face. It checks the
Cloth and Hair rail tools in the new layout: the Cloth rail button opens the
Cloth shelf, clicking an open shell converts it to cloth, and after undo the
shelf `Make cloth` button converts it again; the Hair rail button opens the
Hair shelf, clicking the cube grows guides, and the shelf `Clear hair` button
removes them. It checks Animate Edit Bone drag cancellation with a rigged
cube: a live tail drag is saved while the mouse button is held, then cancelled
with the `1` mode-switch key or a Weight
Erase rail click, and the rest rig
matches the fixture both while the pointer stays held and after release. It
checks the Animate timeline and presets with rigged cube fixtures: a rotation
key scrubs to its 45-degree midpoint pose, Move Bone drags and poses the child
bone, Add Bone joins its parent's tail, the Wave shelf button keys the right
arm chain into a 1.2 s loop and timeline scrubbing moves the pose without
changing the rest rig, Walk replaces those paths with a 1.0 s alternating
leg and arm clip that includes the hips, spine, chest, head, thighs, shins,
feet and arms, then scrubs its stride, and Idle, Talk and Run apply on the same
rig with their 2.0 s, 2.0 s and 0.6 s loops and scrub their poses. With
`--screenshots`, the same check
also captures the first-run and About
reminders, the category/type menus, the missing-kind selection and focused
Generator panel, the export notes and the Paint unwrap hint and panel note,
the Settings fixed Del hint and Del click, the deleted-face result, the Cloth
rail, converted shell and shelf Make cloth result, the Hair rail, grown guides
and cleared cube, the cancelled Edit Bone drags after the mode switch and
rail click, and the Animate preset states (before, Wave, Wave scrubbed, Walk,
Walk scrubbed, Idle scrubbed, Talk, Run scrubbed) for visual inspection. Browser work recovery is checked too: a cube added to the
empty document writes raw bytes to IndexedDB database `simp`, store
`recovery`, key `current`, not to `localStorage`; a
reload and Restore brings the cube back and keeps the copy; a second reload
and Discard removes the copy, and another reload keeps it removed; a hidden
page, an immediate reload and a real tab close right after an edit all flush
the edit before the 5-second autosave; a painted ZIP model flushed on an
immediate reload restores with its texture; an older `localStorage` copy is
moved to IndexedDB and removed from `localStorage`; and a 6 MiB raw copy plus
legacy copy precedence and urgent-store ordering are checked through the
real IndexedDB bridge).
Firefox does not
provide the File System Access file pickers, so the script installs in-page
stand-ins for the pickers, handles and download capture; no real file is read
or written.
Use `--screenshots DIR` to save step screenshots, `--keep` to keep the
temporary profile, logs and failure screenshot, or `--web-dir DIR` to test
another build folder. If `dist/web/` is missing, run `./packaging/build-web.sh`
first. The script cleans up its server, Xvfb and Firefox on success and leaves
the user's desktop and other Firefox windows alone.

Real-picker check (2026-12-18, repeated after the direct-handle
simplification): Chromium-based Google Chrome 157.0.8103.38 (Flatpak;
standalone Chromium was not installed) on private Xvfb `:93` with a private
`XDG_RUNTIME_DIR`, Chrome profile and `dbus-daemon`,
`xdg-desktop-portal-gtk`, `xdg-desktop-portal`, `xdg-document-portal` (started
before `xdg-desktop-portal`) and access to the test folder. Real GTK dialogs
opened from `Ctrl+O` and `Ctrl+Shift+S`: Open loaded `cube.simp` (515 bytes);
Save As wrote `saveas.simp` (identical to the saved cube); after selecting a
face, `Ctrl+S` offered Chrome's `Save changes to cube.simp?` prompt. Cancel
left the file unchanged and kept the handle for a retry that saved 1192 bytes
with selection face `[0]` and status `saved cube.simp`. After Save As, `Ctrl+S`
overwrote `saveas.simp` without a prompt (face `[3]`), while `cube.simp` stayed
at face `[0]`. Cancelling the Save As dialog showed `save cancelled` and left
the old handle working; cancelling the Open dialog showed `cancelled` and kept
the open document and its handle; the next `Ctrl+S` still overwrote
`saveas.simp`. Save opened no new picker and never fell back to a download;
all saved files passed native `simp check` (8 verts, 12 edges, 6 faces, 12
tris). This check was manual; `smoke-web.py` stays the repeatable
mock-picker test.

## Differences from the desktop app

- **Layout:** the browser demo uses the same right-panel sections and order as
  the Release version (`Object`, `Generator`, `Cloth`, `Hair`, `Rig`,
  `ObjectInfo`, `SelectionInfo`, `Shading`, `Tessellation`, `Paint`,
  `LastCommand`, `SelectionButtons`), the focused Generator panel after
  Generate, the Cloth and Hair rail tools, the fixed Delete (`Del`) key, the
  Settings menu and the Animate tools: connected Add/Edit Bone joints on the
  rest skeleton, Move Bone posing, and the shelf timeline with clickable key
  dots, scrubbing, dragging key dots to retime with snapping, selected-bone
  priority on overlapping keys and a moving-bone label, looping playback,
  rotation keyframes and Idle/Walk/Run/Talk/Wave preset buttons. Mobile browser
  layout is not ready because Chrome's bottom bar leaves too little height.
- **Files:** Open uses the browser's open-file picker when it exists and
  keeps the chosen file handle; without that picker it uses the browser's file
  input. Import GLB and reference images use the file input. **Save As** uses
  the browser's save-file picker when it exists and keeps the chosen handle.
  **Save** rewrites the `.simp` file through the current handle. In this
  check, Chrome showed `Save changes to <file>?` when Save wrote through a
  handle from Open; click `Save changes` to allow it. Without a handle, Save
  and Save As fall back to a download. A cancelled or failed Save aborts its
  writable and keeps the current handle for the next try; a rejected save
  picker falls back to a download and clears the old handle. The in-app file
  picker, folder memory, `.bak` backup and desktop `.autosave` files are only
  in the Release version; the browser demo uses its own dialogs and browser
  recovery.
- **Recovery:** Every 5 seconds while the document has unsaved changes, the
  demo keeps one recovery copy in IndexedDB (database `simp`, object store
  `recovery`, record key `current`) as raw bytes, so large painted models do
  not use the small `localStorage` quota. When the page becomes hidden or is
  about to unload, the demo flushes unsaved changes immediately so edits from
  the last 5-second interval are not lost before a reload; the flush starts
  the IndexedDB transaction in the unload event, bypasses older queued recovery
  work and supersedes stale stores or deletes. After a reload, a prompt offers
  **Restore** or **Discard**. Restore loads the copy and keeps the document
  unsaved; Save or Discard removes the copy. Restored documents have no file
  handle, so Save falls back to a download when no handle exists. An older
  `localStorage` recovery copy at `simp.recovery.v1` is moved to IndexedDB
  when the demo starts and then removed from `localStorage`. If browser
  storage is full or not available, the status line or prompt shows the error.
  Escape and backdrop clicks do not dismiss the prompt while there is no
  error; after a failed Restore or Discard, they close it and leave the copy in
  storage.
- **Procedural generators:** the Generator panel has the same category, type
  and subtype dropdowns and focused Generator-only panel as the Release
  version. All 77 kinds stay listed under the 12 categories (`Plants`,
  `Trees`, `Fungi`, `Sea life`, `Creatures`, `Platforms`, `Rocks & minerals`,
  `Tools`, `Buildings`, `Office`, `Building interior`, `Everyday items`);
  Building interior includes `carpet`, a shag rug that grows Hair > Fur.
  `Creatures` opens a subtype row for Biped (Man, Woman, Sasquatch, Alien) and
  Quadruped (Dog, Cat, Bear, Fox, Koala, Capybara, Snake). In the Release
  version furry kinds (`quadruped`, `dog`, `cat`, `bear`, `fox`, `koala`,
  `capybara`, `biped`, `biped_sasquatch` and `carpet`) grow Hair > Fur with
  bare eyes and noses (`biped_man`, `biped_woman` and `biped_alien` stay
  bare, and `carpet` is the only furnishing with fur); the Hair model menu in
  both builds offers Fur. Nine generator kinds run in the
  browser: `plant`, `fern`, `bushy_tree`, `leafy_tree`, `pine`, `mushroom`,
  `coral`, `fish` and `octopus`. The other kinds, types and subtypes keep
  their menu entries with `(Release version only)` and a note; choosing one shows where the feature
  would be and `Generate` reports that it is only in the Release version. The
  focused panel stays until N, a mode change or choosing another tool restores
  the full panel. Generate adds the new shape beside the current model and
  keeps existing paint, rig, hair and mask state; a new seed changes the added
  shape (for `leafy_tree` branch count, crown spread and leaf settings follow
  the seed too), and turning Auto random seed off repeats the visible seed.
- **Exports:** model and hair-card exports are only in the Release version.
  The demo command bar (`Ctrl+K`) still finds `io.export` and
  `io.export_impostor` and shows a Release-only note; running either shows the
  same note in the status line.
- **UV unwrap:** Paint's Auto unwrap works in the browser with a deterministic
  box projection instead of the native xatlas unwrapper. The button hint and
  Paint panel note that full unwrap is only in the Release version.
- **Demo reminders:** the loading page, first-run screen, initial status line
  and About section say this is a browser demo and name the Release-only
  features: more generators, exports and full UV unwrap.
- **Settings:** settings (`version: 2`) and shortcut choices are stored in
  browser `localStorage` under `simp.settings.v1`. Older saved settings
  migrate to the new Model defaults and ignore the old Delete letter. Delete
  stays fixed to `Del` and is not rebindable.

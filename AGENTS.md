# AGENTS.md — Engineering Rules for Lekhani

Instructions and constraints for AI agents developing the Lekhani Bengali IME.

## 1. Non-Negotiable Directives
- **Sub-Microsecond Hot Path**: Keystroke processing and scoring must execute in **< 100 µs**. Never block the GUI or input event loop.
- **Strict Memory Budget**: Keep `fcitx5` daemon RSS **< 60 MB**. Spawning new windows must produce **0 MB** model growth.
- **Stability**: Zero unhandled panics (`unwrap()` / `expect()` on user input is forbidden). Gracefully fallback on missing/corrupted models.
- **Privacy**: 100% on-device. Zero network telemetry.
- **Fidelity**: Strict Avro phonetic muscle memory compatibility, accurate conjuncts (juktoborno), and contextual homophone ranking.

## 2. Memory & Architecture Rules
- **Thin Desktop Shell Boundary**: `lekhani` owns OS input-method integrations (Linux IBus/Fcitx5, Windows TSF/Low-Level Hook) and Desktop UI (Slint/Win32 tray, candidate popup, OSD). All transliteration, N-gram/neural scoring, and ranking belong in `lekhani-engine`—never duplicate engine pipelines or config-reload races across backends.
- **Desktop Input Behavior**:
  - Desktop uses **deterministic hardware keycodes** (no touch-slop spatial fuzzing), supporting modifier shortcuts (`Ctrl`, `Alt`, `Shift`, `AltGr`, `F12`), `Left`/`Right` cursor passthrough, and `Tab`/`Up`/`Down`/`1..5` candidate navigation.
  - Windows TSF (`lekhani-tsf`) must manage native `ITfComposition` spans rather than dropping keystrokes; Windows low-level hooks (`win_hook.rs`) must reset/commit preedit on foreground window focus changes (`SetWinEventHook`) and use poison-safe mutex recovery (`unwrap_or_else(|e| e.into_inner())`) instead of `.unwrap()`.
  - `lekhani-ffi` config auto-reload must never overwrite an explicit runtime layout switch unless `config.toml` was externally modified.
- **Shared Singletons (`Arc` / `OnceLock`)**: Desktop IMEs create a new session per window. Dictionaries, layout maps, and language models MUST be wrapped in `Arc` — window creation must be an $O(1)$ 8-byte pointer bump.
- **Bounded Single-Allocation Policy**: Fast-path Trie parsing in `lekhani-parser` remains strictly zero-allocation on byte slices. Candidate suggestion pipelines use bounded, pre-allocated buffers (`Vec::with_capacity(8)`) avoiding realloc churn. Shared models use `Arc` with $O(1)$ pointer bumps.
- **Cap Collections**: Next-word continuations map capped to `MAX_CONTINUATIONS = 6`. Call `.shrink_to_fit()` on collections after loading.
- **Compact Shipped Model**: Keep `bengali_lm.bin` **< 6 MB**. Prune low-frequency long-tail N-grams.

## 3. Product & Code Hygiene
- **User vs Dev Separation**: Keep user CLI and GUI clean and jargon-free. Developer tools belong strictly under `lekhani dev <train|eval|benchmark>`.
- **Code Shield**: Do not mangle code tokens (`camelCase`, URLs, markdown backticks) when active.
- **Atomic Git Commits**:
  - Make small, focused, atomic git commits that represent a single logical change.
  - Write clear, imperative commit messages (e.g. `perf: intern language model strings to reduce memory`).
  - Never bundle unrelated refactors, features, or formatting changes together.
  - **Never commit raw training corpus files** (`*.txt`, `*.corpus`, `*.bz2`) to Git.

## 4. Mandatory Verification Checklist
Before concluding tasks:
1. `cargo run --release -p lekhani-cli -- dev eval` $\rightarrow$ Latency < 200 ns/eval, 5/5 homophones pass.
2. `cargo test --workspace --release` $\rightarrow$ 100% tests pass across all crates.
3. `ps aux | grep fcitx5` $\rightarrow$ Verify RSS remains flat and lightweight.

## 5. Platform Security, Lifetime & Packaging Guardrails (Learned from Ecosystem Audit)
1. **Windows TSF & Compatibility Hook**:
   - Track `SERVER_LOCK_COUNT` across **both** `LekhaniTextInputProcessor` and `LekhaniClassFactory` lifetimes, return `CLASS_E_CLASSNOTAVAILABLE` on CLSID mismatch, and use `AtomicIsize` (never `static mut`) for `DLL_INSTANCE`.
   - Always guard password/private/PIN/URL/email/read-only contexts via `ITfInputScope` (`GUID_PROP_INPUTSCOPE`) + `TS_SD_READONLY` + compartments in TSF, and `ES_PASSWORD` in `win_hook.rs`.
   - Always use `GetAsyncKeyState()` (not thread-local `GetKeyState()`) for modifier state in `WH_KEYBOARD_LL`.
   - Bind only the user's configured `toggle_key` globally (never unconditionally hijack `F12` + `Ctrl+Space`), guard `DestroyIcon()` aliasing, and clean up `HKCU\...\Run\Lekhani` and `CTF\TIP\{...}` keys on uninstall.
2. **Linux Fcitx5 & IBus**:
   - Check `isBypassField` / `ContentType` on key events, retro-correction, **and** candidate selection callbacks.
   - Always convert UTF-8 character cursor offsets to byte offsets (`fcitx::utf8::ncharByteLength`) before `substr()`.
   - Keep `lekhani_engine_set_layout()` per-IC in-memory (never clobber global `config.toml`), double-fork `spawnSettings()`, reset `alt_gr` on IBus `focus_out()`, pass through `Super`/`Meta` shortcuts, and handle `SIGTERM` cleanly.
   - Guard Unix `stats.json` read-modify-write with `File::lock()` on sibling `stats.lock`.
3. **Packaging & Release Hygiene**:
   - Always read versions dynamically from `Cargo.toml`, include `lekhani-settings` in every Linux & Windows package, and exclude dead weight (`dictionary.json`, `phonetic_overrides.json`, unused `english_dict.bin`).
   - Never set `continue-on-error: true` on release-blocking package jobs in `packages.yml`.
   - In `get.sh` / `install.sh`, filter assets by arch & framework, never swallow `dpkg -i` errors with `|| true`, drop privileges before reloading IME daemons under `sudo`, and use `pkill -x` instead of `pkill -f`.

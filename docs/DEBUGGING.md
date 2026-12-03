# Debugging GodotHelix

How to read a GodotHelix log. Aimed at anyone diagnosing a problem or filing a
bug report. You do not need to know the codebase.

If you are *writing* a log call rather than reading one, you want
[LOGGING.md](https://github.com/hmdfrds/godot-helix/blob/main/LOGGING.md) instead.

## Quick Reference

```
error  =  invariant violation, should-never-happen bug
warn   =  recoverable degradation, fallback used
info   =  lifecycle milestone (once per session or user action)
debug  =  per-operation (one story per discrete user action)
trace  =  per-keystroke, per-frame, per-effect
```

---

## Reading the Logs

### How to enable

In Godot: **Editor → Editor Settings → Plugins → GodotVim → Log Level** (the
settings keep their GodotVim name). Set to `Debug` for bug reports, `Trace`
to see every key. Logs appear in Godot's
**Output** panel (bottom dock).

All log levels are available in both debug and release builds.

### In the Android editor

The same lines go to the device's log under the tag `godot`. With USB or
wireless debugging on, read them from a computer with `adb`:

```bash
adb logcat -s godot
```

`adb logcat -s godot > output.log` saves them for the patterns below.

### What a line looks like

Each line starts with its level and the module that wrote it, the crate
prefix dropped and at most two path segments kept:

```
[DBG][plugin::attach] Attached to editor #12345
[DBG][host::dispatch] host::execute: WriteFile { path: None, force: false }
[TRC][plugin::input] gui_input: key=<C-w> outcome=engine-consumed
```

`Info`, `Warn` and `Error` lines carry the module but no level tag; Godot
prints warnings and errors with its own `WARNING:` and `ERROR:` prefixes.
Problems in your `config.toml` are printed whatever the Log Level, as
`GodotHelix config {path}: {problem}`.

At `Trace`, every key the script editor receives produces a `gui_input:` line
saying whether GodotHelix took it (`engine-consumed`) or handed it to Godot
(`passthrough`). There is no per-key summary of what the engine did with it;
the status bar and the next `Debug` lines (a host request, a file save, a
config load) tell that part.

### Common grep patterns for debugging

```bash
# All errors and warnings (first thing to check in any bug report)
grep -E 'ERROR|WARNING' output.log

# Every key and whether GodotHelix or Godot handled it (Trace)
grep 'gui_input: key=' output.log

# Editor lifecycle (attach/detach)
grep -E 'Attached|Detached' output.log

# Requests to Godot: saves, quits, opens, focus moves, shortcuts
grep -E 'host::execute|file::|buffer::switch|action:' output.log

# A save refused outside the script editor's current script (E382)
grep 'file::save refused' output.log

# Shell commands (only when Shell Execution is Enabled)
grep 'shell:' output.log

# Godot commands such as :run, :GodotBreakpoint, :Scene
grep 'custom_ex_command' output.log

# Config loading: which file, how many problems, and each problem
grep -E 'config .* problem|GodotHelix config' output.log

# Panel bindings: rejected [panel] entries and rebuilds
grep 'panelmap:' output.log

# Completion popup keys and the panel binding layer
grep -E 'completion:|sequence:|input: consumed' output.log
```

### Limitations

- **Logs are ephemeral.** Godot's Output panel has no persistence or rotation.
  Copy the output before closing the editor.
- **`cargo test` does not capture logs.** The `logging.rs` guard
  (`safety::engine_loaded()`) silently discards logs outside Godot.
  Log-dependent behavior cannot be tested in unit tests.

---

## Filing a bug report

Set **Log Level** to `Debug`, reproduce the problem, and paste the Output
panel into the issue. If the log is long, the `grep` patterns above will
usually narrow it faster than trimming by hand: the errors-and-warnings
pattern is the right first thing to run.

Include the Godot version, your OS, and your keyboard layout. Layout matters
more than it sounds: several past defects reproduced only on Colemak, Dvorak
or AZERTY, because a key's *position* and the character it produces differ
there. If a key in the script editor misbehaves, `:panelmap {key}` prints how
it resolves there and is worth pasting too; for completion keys it prints a
counterfactual section resolving the key as if the popup were open. It answers
for the script editor, because `:` only works there. For a popup key, also say
what Editor Settings > Shortcuts has under Completion Accept, Completion
Replace and Completion Query, since those decide Enter, Tab and Ctrl+Space.
For a key in a dock or panel, paste the output of bare `:panelmap`, which
lists every binding by surface, and say which dock had focus.
If you use a `config.toml`, attach it too.

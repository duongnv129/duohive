# Text editor for prompts and tasks — Implementation Plan

**State:** Shipped in 0.1.0-alpha.9 (#102) · the hand check (PE.13 step 2) is open

**History:** Plan, 2026-12-22. Designed with the author, who chose a full editor view for prompts over a growing field and over `$EDITOR`, text that follows the window's width up to 80 columns, one editor shared with Give work (where `enter` still gives the work), and `shift+enter` as a rebindable new-line key.
Revised 2026-12-23 after the author tried it: the text is written inside the form instead of over it, and Give work looks and works the same (PE.10 to PE.13).

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Prompts and Give work tasks are written in one shared text editor, and `shift+enter`, which the user can rebind, adds a line in every multi-line text.

**Architecture:** `TextEditor` holds a text, its cursor and its scroll, and is told the rectangle it is drawn in on every call. A form, the Give work dialog and the first-run wizard each hold one and draw it in the same text box. The new-line key is a binding like the others, and the terminal is asked to report `shift+enter` apart from `enter`.

**Tech Stack:** Rust 1.99.0, the pinned Ratatui and crossterm (0.29 has the kitty keyboard flags), insta. No new dependency.

**Spec:** [PRD *Should* row on the text editor](../product/prd.md) · [UI §4.3, §4.4.1 *Prompts*, §4.4.3, §4.5, §4.10 *New line*, §4.11](../ux/ui-spec.md#443-prompt-editor) · [TD §3.1 *Text editor*, *The new-line key*](../design/technical-design.md#31-layers)

## Global Constraints

- [AGENTS.md](../../AGENTS.md) and [Phase 0's](phase-0-plan.md#global-constraints): `make check` before every commit; test first; no `unwrap`/`expect` outside tests; conventional commits, no `Co-Authored-By`, no trace of Claude or Anthropic, never push.
- Work on `feat/prompt-editor`. Only `crates/duohive-tui` and docs change.
- `forms/mod.rs`, `render/form.rs`, `input.rs` and `keymap.rs` are over the 800-line ceiling: new code goes in new files, and those gain only calls (`keymap.rs`: the new action's arms).
- Constants, used nowhere as literals: `EDITOR_MAX_COLS = 80`, `PROMPT_MAX_ROWS = 4`, and the existing `WHEEL_LINES = 3`.
- Copy, exact: `enter new line · ctrl+s done · esc cancel`, `Discard your changes?  y discard · n keep editing`, `line <n> of <total>`, `… +<n> lines` (`… +1 line`), footer ` enter edit prompt · tab next field · ctrl+s save · esc cancel`, `tab to pick another`, `this terminal sends <key> as enter · alt+enter works`.
- `alt+enter` adds a line everywhere it does today, whatever the binding.
- In Typing mode only the new-line key changes what an agent receives; `keys_out.rs` is untouched.

## Decisions

| # | Decision |
|---|---|
| PE-D1 | The prompt editor is a state of its host (`Form`, `FirstRun`), not a `Dialog` variant, so a card's edit form and an engine refusal keep working as they do. |
| PE-D2 | `ctrl+s` in the prompt editor returns to the form and does not save it; a second `ctrl+s` saves the form. |
| PE-D3 | "Line" means a row as shown, in the counter, `Home`/`End`, `↑↓` and the preview's `… +n lines`. |
| PE-D4 | Typing and pasting on the focused preview do nothing; the footer says `enter edit prompt`. Supersedes DSP-D6 and DSP.6's `↑↓` inside the box. |
| PE-D5 | The wheel scrolls the text and pulls the cursor along at the edge, so the cursor is always in view. |
| PE-D6 | No selection, undo or `$EDITOR` in this version. |
| PE-D7 | In Give work `enter` gives the work, and `↑↓` move in the task; they pick a role's agent only with "Goes to" focused. |
| PE-D8 | A terminal that can't report `shift+enter` sends it as `enter`, which in Give work gives a half-written task. DuoHive can't detect that key press, so the hints name `alt+enter` until the terminal has said it supports the protocol. |
| PE-D9 | The chat input gets the new-line key but stays the one-line view it is: `@` and `/` suggestions own its `↑↓` and `tab`. |
| PE-D11 | The text is written in a box inside its form; there is no editor over the form, no preview and no Done. Supersedes PE-D1, PE-D2 and PE-D4, and the copy and constants of PE.4 to PE.6 and PE.8. |
| PE-D12 | `enter` adds a line in a task too, and `ctrl+s` or the button gives the work. Supersedes PE-D7's `enter`; `↑↓` still pick an agent only in "Goes to". PE-D8 no longer matters in Give work. |
| PE-D13 | Text you wrote is lost only after a yes: `esc` and `Cancel` ask in a form whose prompt changed and in Give work with a task. In first-run setup `esc` goes back a step and keeps the text, so it does not ask. |
| PE-D10 | Typed to an agent, the new-line key is sent as `C-j`. Checked 2026-12-22 through tmux, without submitting: Claude Code 2.1.355 and OpenCode 2.2.5 both add a line for `C-j` and for `M-Enter`. `C-j` is chosen since it has no `Escape` byte, which could close a CLI's dialog. DuoHive has no input box of its own over the agent's. |

## Order of work

1. **PE.1 and PE.2** make `shift+enter` add a line in the agent pane, the chat and Give work.
2. **Checkpoint:** stop there for the author to try it (PE.2 step 6). PE.3 starts after their answer.
3. **PE.3 to PE.8** build the shared editor and move the prompts, Give work and first-run setup to it.
4. **PE.9** records it and lists the full hand check.
5. **PE.10 to PE.13** move the text into the forms (PE-D11, PE-D12).

Execution: native, in one session with superpowers:executing-plans and one review of the whole branch at the end, with local commits only.

## Review Focus

1. The window is resized, or becomes too small for the editor, while it is open: the text re-wraps, the cursor stays on the same character, nothing panics and no text is lost (PE.4, PE.5, PE.7).
2. `shift+enter` in a terminal without the protocol, or inside the user's own tmux: the hint says `alt+enter`, and start-up neither hangs nor loses keys typed meanwhile (PE.2).
3. `new_line = "n"`, `"enter"` or `"ctrl+s"` hand-written in `settings.toml`: refused with the usual notice, so `n` can still be typed and `enter` still gives the work (PE.1).
4. The agent's state changes, or a role's free agents change, while a long task is being written: the text, cursor and scroll survive (PE.7).
5. A prompt hand-edited in `org.toml` with tabs, wide characters or a trailing newline, closed with Done unchanged: the value is byte for byte the same (PE.4).
6. `esc` pressed twice quickly after an edit: the second one keeps editing, it never discards (PE.4).
7. A click or wheel on the frame, the stacked prompts or empty space: the cursor goes nowhere wrong, and nothing behind reacts (PE.6).

---

### Task PE.1: New line as a rebindable key

**Files:**
- Modify: `crates/duohive-tui/src/keymap.rs`, `crates/duohive-tui/src/input.rs` (`form_key`, `chat_key` and their callers)
- Create: `crates/duohive-tui/src/keymap/new_line.rs` (the rules below, as an `impl Keymap`/`impl Binding`)
- Test: `crates/duohive-tui/src/keymap/new_line_tests.rs`, `crates/duohive-tui/src/input/keymap_tests.rs`

**Interfaces:**
- Produces:
  - `ActionId::NewLine`: id `new_line`, label `New line`, default `shift+enter`, last in `ActionId::ALL` (now 19); `Context::Text`, its only context
  - `pub fn reserved_for(&self, action: ActionId) -> bool` on `Binding`: `is_reserved()` for every other action; for `NewLine`, anything that types a character, plain `enter`, and the text editor's own keys
  - `pub fn is_new_line(&self, k: &KeyEvent) -> bool` on `Keymap`: the binding, or `alt+enter`

- [ ] **Step 1: Write the failing tests**

```rust
fn enter(mods: KeyModifiers) -> KeyEvent {
    KeyEvent::new(KeyCode::Enter, mods)
}

#[test]
fn shift_enter_and_alt_enter_are_new_line_and_enter_is_not() {
    let k = Keymap::default();
    assert!(k.is_new_line(&enter(KeyModifiers::SHIFT)));
    assert!(k.is_new_line(&enter(KeyModifiers::ALT)));
    assert!(!k.is_new_line(&enter(KeyModifiers::NONE)));
}

#[test]
fn a_rebound_new_line_frees_shift_enter_and_keeps_alt_enter() {
    let mut k = Keymap::default();
    k.rebind(ActionId::NewLine, bind("ctrl+j")).unwrap();
    assert!(k.is_new_line(&KeyEvent::new(KeyCode::Char('j'), KeyModifiers::CONTROL)));
    assert!(!k.is_new_line(&enter(KeyModifiers::SHIFT)));
    assert!(k.is_new_line(&enter(KeyModifiers::ALT)));
    assert_eq!(k.overrides(), BTreeMap::from([("new_line".into(), "ctrl+j".into())]));
}

#[test]
fn new_line_refuses_keys_that_type_or_that_the_editor_uses() {
    for key in ["enter", "n", "shift+n", "space", "tab", "esc", "up", "home", "pgup",
                "backspace", "ctrl+s", "ctrl+c", "ctrl+q", "alt+left", "ctrl+right", "alt+b", "alt+f"] {
        let r = Keymap::default().rebind(ActionId::NewLine, bind(key));
        assert!(matches!(r, Err(RebindError::Reserved(_))), "{key}");
    }
    for key in ["shift+enter", "ctrl+enter", "alt+enter", "f2", "ctrl+j", "alt+n"] {
        assert!(Keymap::default().rebind(ActionId::NewLine, bind(key)).is_ok(), "{key}");
    }
}

#[test]
fn other_actions_still_cannot_take_enter() {
    let r = Keymap::default().rebind(ActionId::New, bind("shift+enter"));
    assert!(matches!(r, Err(RebindError::Reserved(_))));
}

#[test]
fn a_saved_new_line_that_types_falls_back_with_a_notice() {
    let saved = BTreeMap::from([("new_line".to_owned(), "n".to_owned())]);
    let (k, notices) = Keymap::from_settings(&saved);
    assert_eq!(k.key(ActionId::NewLine).label(), "shift+enter");
    assert_eq!(notices, ["ignored in settings.toml: new_line · using the default"]);
}
```

In `keymap_tests.rs`: `new_line_key_maps_in_the_chat_and_give_work` (`shift+enter` and `alt+enter` give `Action::NewLine` in both, plain `enter` gives `Enter` and `DialogEnter`; after a rebind to `f2`, `f2` does and `shift+enter` is `enter` again), and `typing_mode_sends_the_new_line_key_as_ctrl_j`: with a running agent being typed to, `shift+enter` and `alt+enter` give `UiEffect::Pane(PaneInput::Key(PaneKey::Ctrl('j')))` and plain `enter` gives `PaneKey::Enter`; after a rebind to `f2`, `f2` gives `Ctrl('j')` and `shift+enter` gives `Enter`; `ctrl+j` itself gives `Ctrl('j')` whatever the binding, as today.

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p duohive-tui keymap`
Expected: compile errors for `ActionId::NewLine` and `is_new_line`.

- [ ] **Step 3: Implement**

`Binding::matches` ignores `shift` on keys other than letters; make it compare `shift` when the key is `Enter`. `rebind` and `from_settings` use `reserved_for`. `map_key` checks `is_new_line` before `form_key` and `chat_key`, for a Give work dialog, a form and the chat. In Typing mode it turns such a key into `Action::Type` of `ctrl+j`, before `typing_key`.

- [ ] **Step 4: Run them, and review the Keys screen snapshots (one new row)**

Run: `cargo test -p duohive-tui`
Expected: PASS.

- [ ] **Step 5: Commit** `feat(tui): a rebindable new-line key, shift+enter by default`

### Task PE.2: Ask the terminal for shift+enter, and name a key that works

**Files:**
- Modify: `crates/duohive-tui/src/app/terminal.rs`, `crates/duohive-tui/src/app.rs` (`InputEvent`), `crates/duohive-tui/src/model.rs`, `crates/duohive-tui/src/forms/give_work.rs` (`hint`), `crates/duohive-tui/src/chat.rs` (`/help`), `crates/duohive-tui/src/render/{header,help,keys_editor}.rs`
- Test: `app/terminal.rs`'s tests, `input/chat_tests.rs`, `render/help_tests.rs`, `forms/tests/give_work.rs`

**Interfaces:**
- Consumes: PE.1's `ActionId::NewLine`.
- Produces:
  - `InputEvent::KeysReported(bool)`, sent once by the input thread
  - `pub keys_reported: bool` on `UiModel`, `false` until that event
  - `pub fn new_line_label(&self, keys_reported: bool) -> String` on `Keymap`: `alt+enter` when the binding is `enter` with `shift` or `ctrl` and `keys_reported` is false, else the binding's label

- [ ] **Step 1: Write the failing tests**

- `input_modes_push_and_pop_the_keyboard_flags`: into a `Vec<u8>`, `input_modes_on` writes `\x1b[>1u` and `input_modes_off` writes `\x1b[<1u`.
- `new_line_label_names_a_key_that_works`: default and not reported gives `alt+enter`; default and reported gives `shift+enter`; rebound to `f2` gives `f2` both ways.
- `hints_follow_the_terminal`: the Give work hint, the chat footer, `/help` and the key map show `alt+enter new line` before `KeysReported(true)` and `shift+enter new line` after it.
- `the_keys_screen_says_when_the_terminal_cannot`: with New line selected and nothing reported, the screen contains `this terminal sends shift+enter as enter · alt+enter works`; not once reported, and not when rebound to `f2`.

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p duohive-tui`
Expected: compile errors for the new names.

- [ ] **Step 3: Implement**

Push `KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES` in `input_modes_on` and pop it in `input_modes_off`, which already cover exit, panic and `$EDITOR`. `read_input` calls crossterm's `supports_keyboard_enhancement()` once before its loop and sends the answer (an error is `false`): it is the only thread that reads events, so it cannot fight `event::poll`, and the first frame does not wait for it.

- [ ] **Step 4: Run them to see them pass**

Run: `cargo test -p duohive-tui`
Expected: PASS.

- [ ] **Step 5: Commit** `feat(tui): tell shift+enter from enter where the terminal can`

- [ ] **Step 6: Checkpoint, by the author (not an agent),** in a build of this branch in iTerm2. Stop here until they answer.
  - Typing to a running Claude Code agent, an OpenCode agent and Duo: `shift+enter`, `alt+enter` and `ctrl+j` each add a line, and `enter` sends.
  - The chat and Give work: `shift+enter` adds a line and the hints name it.
  - Settings, Key bindings: New line is listed and can be changed.
  - `esc`, `tab`, `ctrl+c` and the arrows still work while typing to an agent, since the terminal now reports keys differently.

### Task PE.3: Text moves in `LineEdit`

**Files:**
- Modify: `crates/duohive-tui/src/forms/line_edit.rs`
- Test: `crates/duohive-tui/src/forms/line_edit/tests.rs`

**Interfaces:**
- Consumes: the existing private `row_of`, `columns` and `wrap(cells)`.
- Produces, on `LineEdit`:
  - `pub fn row_start(&mut self, cells: usize)` and `pub fn row_end(&mut self, cells: usize)`
  - `pub fn word_left(&mut self)` and `pub fn word_right(&mut self)`
  - `pub fn place(&mut self, cells: usize, row: usize, col: usize)`: the cursor to a row of `wrap` and a display column, each clamped to the text
  - `pub fn cursor_at(&self, cells: usize) -> (usize, usize)`: the cursor's row in `wrap` and its column
  - `pub fn rows_from(&self, cells: usize, top: usize, n: usize) -> Vec<String>`: up to `n` rows from `top`, without newline marks

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn row_start_and_end_stay_on_the_line() {
    let mut e = LineEdit::new("one\ntwo\nthree");
    e.place(80, 1, 1);
    e.row_end(80);
    assert_eq!(e.cursor(), 7, "after `two`, before its newline");
    e.row_start(80);
    assert_eq!(e.cursor(), 4);
}

#[test]
fn row_end_on_a_wrapped_row_stays_on_that_row() {
    let mut e = LineEdit::new("abcd efgh ijkl");
    e.place(5, 0, 0);
    e.row_end(5);
    assert_eq!(e.cursor_at(5).0, 0);
    assert_eq!(e.cursor(), 4, "before the space the row breaks at");
}

#[test]
fn word_moves_cross_punctuation_and_lines() {
    let mut e = LineEdit::new("run make-test\n  now");
    e.word_left();
    assert_eq!(e.cursor(), 16, "start of `now`");
    e.word_left();
    assert_eq!(e.cursor(), 9, "start of `test`");
    e.word_right();
    assert_eq!(e.cursor(), 13, "end of `test`");
    e.word_right();
    e.word_right();
    assert_eq!(e.cursor(), 19, "stops at the end");
}

#[test]
fn place_clamps_past_the_row_and_past_the_text() {
    let mut e = LineEdit::new("one\ntwo");
    e.place(80, 0, 50);
    assert_eq!(e.cursor(), 3);
    e.place(80, 9, 50);
    assert_eq!(e.cursor(), 7);
}

#[test]
fn place_on_a_wide_character_lands_before_it() {
    let mut e = LineEdit::new("a漢b");
    e.place(80, 0, 2);
    assert_eq!(e.cursor(), 1);
}

#[test]
fn rows_from_gives_the_window_asked_for() {
    let e = LineEdit::new("a\nb\nc\nd");
    assert_eq!(e.rows_from(80, 1, 2), ["b", "c"]);
    assert!(e.rows_from(80, 9, 2).is_empty());
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p duohive-tui line_edit`
Expected: compile errors naming the missing methods.

- [ ] **Step 3: Implement the methods**

A word is a run of alphanumeric or `_` graphemes: `word_left` skips non-word graphemes and then the word, `word_right` the same forward. Every method but the two readers clears `want_col`. Move the "cursor can't rest after a row's last grapheme unless it is the text's end" rule out of `line_move` into a helper that `line_move`, `row_end` and `place` share.

- [ ] **Step 4: Run them to see them pass**

Run: `cargo test -p duohive-tui line_edit`
Expected: PASS, the existing `line_up`/`line_down` tests included.

- [ ] **Step 5: Commit** `feat(tui): move by line and word, and by click, in a text edit`

### Task PE.4: `TextEditor`, and the prompt editor around it

**Files:**
- Create: `crates/duohive-tui/src/text_editor.rs`, `crates/duohive-tui/src/text_editor/tests.rs`, `crates/duohive-tui/src/forms/prompt_editor.rs`, `crates/duohive-tui/src/forms/tests/prompt_editor.rs`
- Modify: `crates/duohive-tui/src/forms/mod.rs` (the module and its re-export), `crates/duohive-tui/src/forms/tests/mod.rs`, `crates/duohive-tui/src/forms/field.rs` (extract `clean_prompt`), `crates/duohive-tui/src/input.rs` (`Action` only)

**Interfaces:**
- Consumes: PE.3's methods.
- Produces:
  - `Action::WordLeft` and `Action::WordRight` (`input.rs`)
  - `pub(crate) fn clean_prompt(text: &str) -> String` in `field.rs`: what `Field::paste` does to a prompt today
  - `pub struct TextEditor` in `text_editor.rs`, deriving `Clone, Debug, Default, PartialEq, Eq`, with a private `edit: LineEdit` and `top: usize`. It never sees `enter`, `esc`, `tab` or `ctrl+s`: those are its host's.
    - `pub fn new(text: &str) -> Self` (cursor at the end) and `pub fn text(&self) -> &str`
    - `pub fn handle(&mut self, a: Action, area: Rect)`: characters, `NewLine`, deletes and moves; other actions do nothing
    - `pub fn paste(&mut self, s: &str, area: Rect)`, `pub fn click(&mut self, at: Position, area: Rect)`, `pub fn wheel(&mut self, up: bool, lines: usize, area: Rect)`
    - `pub fn shown(&self, area: Rect) -> Shown`, with `pub struct Shown { pub rows: Vec<String>, pub cursor: (usize, usize), pub line: usize, pub total: usize }`; `cursor` is `(row in view, column)` and `line` counts from 1
    - `pub fn total_rows(&self, cells: usize) -> usize`
  - `pub struct EditorLayout { pub frame: Rect, pub text: Rect }` and `pub fn editor_layout(screen: Rect, stacked: usize) -> EditorLayout`
  - `pub enum EditorOutcome { Continue, Done(String), Cancel }`
  - `pub struct PromptEditor`, deriving `Clone, Debug, PartialEq, Eq`, with a private `editor: TextEditor`, `original: String` and `asking: bool`; it forwards to `TextEditor` and adds `enter` as a new line, Done, Cancel and the question:
    - `pub fn new(title: String, text: &str) -> Self` (cursor at the end)
    - `pub fn title(&self) -> &str` and `pub fn asking(&self) -> bool`
    - `pub fn handle(&mut self, a: Action, text: Rect) -> EditorOutcome`
    - `pub fn paste(&mut self, s: &str, text: Rect)`
    - `pub fn click(&mut self, at: Position, text: Rect)` and `pub fn wheel(&mut self, up: bool, lines: usize, text: Rect)`
    - `pub fn shown(&self, text: Rect) -> Shown`

- [ ] **Step 1: Write the failing layout tests**

`editor_layout`: the frame leaves one cell free on every side of the screen. The text has one cell of padding inside the border left and right and is at most `EDITOR_MAX_COLS` wide, and the frame is narrowed to fit it and centred. Inside, top to bottom: the stacked rows and a rule (neither when `stacked` is 0), the text, the counter row, the hint row.

```rust
fn screen(w: u16, h: u16) -> Rect {
    Rect::new(0, 0, w, h)
}

#[test]
fn text_follows_the_window_up_to_eighty_columns() {
    assert_eq!(editor_layout(screen(80, 24), 0).text.width, 74);
    assert_eq!(editor_layout(screen(100, 30), 0).text.width, 80);
    let wide = editor_layout(screen(200, 50), 0);
    assert_eq!(wide.text.width, 80);
    assert_eq!(wide.frame, Rect::new(58, 1, 84, 48), "centred, full height");
}

#[test]
fn stacked_prompts_take_rows_from_the_text() {
    assert_eq!(editor_layout(screen(80, 24), 0).text.height, 18);
    assert_eq!(editor_layout(screen(80, 24), 3).text.height, 14);
}

#[test]
fn a_tiny_screen_gives_an_empty_text_area_not_a_panic() {
    for (w, h) in [(0, 0), (1, 1), (5, 3), (80, 4)] {
        let l = editor_layout(screen(w, h), 3);
        let mut e = PromptEditor::new("Own prompt".into(), "one two\nthree");
        e.handle(Action::Up, l.text);
        e.handle(Action::PageDown, l.text);
        e.wheel(false, 3, l.text);
        let _ = e.shown(l.text);
        assert_eq!(e.handle(Action::Save, l.text), EditorOutcome::Done("one two\nthree".into()));
    }
}
```

- [ ] **Step 2: Write the failing editing tests**

The tests from `a_new_width_…` on drive `TextEditor` alone and go in `text_editor/tests.rs`, with `editor` building a `TextEditor` and the text read with `text()`; the ones before it go in `forms/tests/prompt_editor.rs`.

```rust
fn area() -> Rect {
    Rect::new(2, 2, 20, 5)
}

fn editor(text: &str) -> PromptEditor {
    PromptEditor::new("Own prompt".into(), text)
}

#[test]
fn enter_and_the_new_line_key_add_a_line() {
    let mut e = editor("a");
    e.handle(Action::DialogEnter, area());
    e.handle(Action::NewLine, area());
    e.handle(Action::Char('b'), area());
    assert_eq!(e.handle(Action::Save, area()), EditorOutcome::Done("a\n\nb".into()));
}

#[test]
fn done_without_a_change_returns_the_same_bytes() {
    for text in ["a\tb", "漢字 é\n", "  spaced  \n\n", ""] {
        assert_eq!(editor(text).handle(Action::Save, area()), EditorOutcome::Done(text.into()));
    }
}

#[test]
fn esc_closes_an_unchanged_text_and_asks_about_a_changed_one() {
    assert_eq!(editor("a").handle(Action::Esc, area()), EditorOutcome::Cancel);
    let mut e = editor("a");
    e.handle(Action::Char('b'), area());
    assert_eq!(e.handle(Action::Esc, area()), EditorOutcome::Continue);
    assert!(e.asking());
    assert_eq!(e.handle(Action::Esc, area()), EditorOutcome::Continue);
    assert!(!e.asking(), "a second esc keeps editing");
}

#[test]
fn while_asking_only_y_n_and_esc_answer() {
    let mut e = editor("a");
    e.handle(Action::Char('b'), area());
    e.handle(Action::Esc, area());
    for a in [Action::Char('x'), Action::DialogEnter, Action::Save] {
        assert_eq!(e.handle(a, area()), EditorOutcome::Continue);
        assert!(e.asking());
    }
    e.paste("zzz", area());
    e.handle(Action::Char('n'), area());
    assert!(!e.asking());
    assert_eq!(e.clone().handle(Action::Save, area()), EditorOutcome::Done("ab".into()));
    e.handle(Action::Esc, area());
    assert_eq!(e.handle(Action::Char('y'), area()), EditorOutcome::Cancel);
}

#[test]
fn a_new_width_keeps_the_cursor_on_the_same_character() {
    let mut e = editor(&"word ".repeat(30));
    e.handle(Action::WordLeft, area());
    e.handle(Action::Char('X'), area());
    for w in [7, 60, 20] {
        let _ = e.shown(Rect::new(2, 2, w, 5));
    }
    e.handle(Action::Char('Y'), Rect::new(2, 2, 60, 5));
    assert!(e.text().ends_with("XYword "), "{}", e.text());
}

#[test]
fn the_view_follows_the_cursor_and_counts_lines() {
    let mut e = editor("1\n2\n3\n4\n5\n6\n7\n8");
    let s = e.shown(area());
    assert_eq!((s.rows.len(), s.line, s.total), (5, 8, 8));
    assert_eq!(s.rows[4], "8");
    e.handle(Action::PageUp, area());
    assert_eq!(e.shown(area()).line, 3);
    e.handle(Action::PageUp, area());
    assert_eq!(e.shown(area()).rows[0], "1");
}

#[test]
fn the_wheel_scrolls_and_pulls_the_cursor_along() {
    let mut e = editor("1\n2\n3\n4\n5\n6\n7\n8");
    e.wheel(true, 3, area());
    let s = e.shown(area());
    assert_eq!((s.rows[0].as_str(), s.line), ("1", 5));
}

#[test]
fn a_click_places_the_cursor_and_ignores_the_frame() {
    let mut e = editor("one\ntwo");
    e.click(Position::new(3, 2), area());
    assert_eq!(e.shown(area()).cursor, (0, 1));
    e.click(Position::new(0, 0), area());
    assert_eq!(e.shown(area()).cursor, (0, 1), "outside the text: unmoved");
    e.click(Position::new(9, 6), area());
    assert_eq!(e.shown(area()).cursor, (1, 3), "below the text: its end");
}

#[test]
fn paste_keeps_line_breaks_and_turns_tabs_to_spaces() {
    let mut e = editor("");
    e.paste("a\r\nb\tc", area());
    assert_eq!(e.text(), "a\nb c");
}
```

- [ ] **Step 3: Run them to see them fail**

Run: `cargo test -p duohive-tui _editor`
Expected: compile errors for the missing modules.

- [ ] **Step 4: Implement both files**

`handle`, `paste` and `click` end by clamping `top` so the cursor's row is in view; `shown` applies the same clamp to a copy, since the width may have changed since the last action. A zero-sized text area is treated as 1×1. `PageUp`/`PageDown` move the cursor by the text height with `line_up`/`line_down`. Draw a tab as one space in `Shown::rows` and count it as one column in `line_edit::columns`; the text keeps the tab.

- [ ] **Step 5: Run them to see them pass**

Run: `cargo test -p duohive-tui edit`
Expected: PASS.

- [ ] **Step 6: Commit** `feat(tui): add a shared text editor and the prompt editor's state`

### Task PE.5: Draw the editor

**Files:**
- Create: `crates/duohive-tui/src/render/prompt_editor.rs`, `crates/duohive-tui/src/render/prompt_editor_tests.rs`
- Modify: `crates/duohive-tui/src/render/mod.rs` (the modules), `crates/duohive-tui/src/forms/mod.rs` (`Form::editor`), `crates/duohive-tui/src/render/form.rs` (`draw_form` hands over), `crates/duohive-tui/src/render/header.rs` (footer)

**Interfaces:**
- Consumes: PE.4's `PromptEditor`, `editor_layout`, `Shown`; `draw_stacked` in `render/form.rs`, made `pub(super)`.
- Produces:
  - `pub editor: Option<PromptEditor>` on `Form`, `None` from `Form::build`
  - `pub(super) fn draw_text(buf: &mut Buffer, area: Rect, e: &TextEditor, p: &Palette) -> Position`: the rows of a `TextEditor` in `area`, and the cursor's cell; also for PE.7
  - `pub(super) fn draw(buf: &mut Buffer, area: Rect, stacked: &[(String, Option<String>)], e: &PromptEditor, p: &Palette) -> Option<Position>`: the terminal cursor's cell, or `None` while asking

- [ ] **Step 1: Write the failing tests**

Build the forms with `Form::edit_agent` on the example org and set `f.editor` directly.

- `editor_80x24`, `editor_160x48`: snapshots with three stacked prompts and the four-line text of UI §4.4.3's mock-up.
- `editor_asking_80x24`: a snapshot; the hint row reads `Discard your changes?  y discard · n keep editing`.
- `editor_has_no_rule_without_stacked_prompts`: with the org form, the row under the top border is the first row of text.
- `editor_cursor_sits_on_the_text`: the returned position is `text.x + column, text.y + row` for a cursor in the second row.
- `editor_redraws_at_every_size`: for widths 1 to 100 and heights 1 to 30, `draw` returns without a panic.
- `editor_hint_is_clickable`: `keys_at` on `ctrl+s done` gives `[Action::Save]`, on `esc cancel` gives `[Action::Esc]`, and while asking, on `y discard` gives `[Action::Char('y')]` and on `n keep editing` gives `[Action::Char('n')]`.
- `footer_shows_the_editors_keys`: with the editor open the footer is ` enter new line · ctrl+s done · esc cancel`.

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p duohive-tui prompt_editor_tests`
Expected: FAIL (no `draw`, no `Form::editor`).

- [ ] **Step 3: Implement `draw`**

The frame, title and background are `frame_box`'s style at `editor_layout(..).frame`. The counter is right-aligned in `fg.muted`; the question is in `status.attention`. `draw_form` starts with `if let Some(e) = &f.editor { return super::prompt_editor::draw(..) }`.

- [ ] **Step 4: Run them, and read each new snapshot against UI §4.4.3 before accepting it**

Run: `cargo test -p duohive-tui prompt_editor_tests`
Expected: PASS.

- [ ] **Step 5: Commit** `feat(tui): draw the prompt editor`

### Task PE.6: The form's preview, and opening the editor

**Files:**
- Delete: `crates/duohive-tui/src/forms/prompt_keys.rs`
- Modify: `crates/duohive-tui/src/forms/prompt_editor.rs` (the `impl Form`), `forms/mod.rs` (`handle`, `paste`), `forms/field.rs` (`apply`, `paste`, `height`), `render/form.rs` (`control_text`, `draw_prompt_row`, `record_field`), `render/header.rs`, `input.rs` (`map_key`, `form_action`, `paste`), `input/mouse.rs` (`on_dialog`), `forms/line_edit.rs` (remove `window_rows` and its tests)
- Test: `forms/tests/prompt.rs` (rewritten), `forms/tests/keys.rs`, `input/mouse_tests.rs`, `input/tests.rs`

**Interfaces:**
- Consumes: everything above.
- Produces:
  - `pub screen: Rect` on `Form`, set from `UiModel::screen` by `form_action`, `paste` and the mouse before they act
  - `impl Form { pub(super) fn editor_key(&mut self, a: Action, org: &Org) -> Option<FormOutcome>; pub fn editor_text_area(&self) -> Option<Rect> }`
  - `pub(super) fn editor_key(k: KeyEvent) -> Option<Action>` in `input.rs`, used by `map_key` when the open form has an editor

- [ ] **Step 1: Write the failing tests**

In `forms/tests/prompt.rs`, replacing the tests of `↑↓` inside the box:

- `arrows_step_past_the_prompt`: a four-line prompt focused, `Up` focuses Worktrees and `Down` focuses Save.
- `enter_opens_the_editor_with_the_prompt`: `f.editor` is set, its title is `Own prompt · billing-api` and `shown` holds the text.
- `titles_name_the_node`: `Role prompt · Backend`, `Team prompt · Payments`, `Org prompt`, and `Own prompt` for a new agent with no name.
- `typing_and_pasting_on_the_preview_change_nothing`: `edit(&org)` is equal before and after.
- `done_puts_the_text_in_the_form_and_saves_nothing`: after `ctrl+s` in the editor the outcome is `Continue`, `f.editor` is `None`, the prompt is focused, and `f.edit(&org)` carries the new prompt; a second `ctrl+s` gives `FormOutcome::Edit`.
- `cancel_leaves_the_form_as_it_was`: `esc`, `y`: `f.edit(&org)` is unchanged and the form is open.
- `done_with_only_spaces_inherits`: the edit's prompt is `None`.
- `preview_shows_four_rows_from_the_start_and_counts_the_rest`: six one-word lines show `row-1` to `row-4` and `… +2 lines`; five show `… +1 line`; four show no such row.
- `form_with_a_long_prompt_keeps_buttons_at_80x24`: a 20-line prompt in the agent form with three stacked prompts and the running footer still draws `[ Save ]` and `[ Cancel ]`.
- `a_card_forms_editor_returns_to_the_form`: from `form_for_card`, `esc` in the editor leaves `Dialog::Form`, and approving after Done sends the edited prompt.

In `input/tests.rs`: `editor_keys_map`: `alt+←`, `ctrl+←` and `alt+b` give `WordLeft`; `alt+→`, `ctrl+→` and `alt+f` give `WordRight`; `PgUp`/`PgDn` give `PageUp`/`PageDown`; `tab` and `ctrl+c` give `None`; `q` gives `Char('q')`.

In `input/mouse_tests.rs`: `click_on_the_preview_opens_the_editor` (on its first and on a later row), `click_in_the_editor_moves_the_cursor`, `wheel_in_the_editor_scrolls_three_lines`, and `a_click_beside_the_editor_does_nothing` (on the org tree behind it: the selection and the draft are unchanged).

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p duohive-tui`
Expected: the new tests FAIL.

- [ ] **Step 3: Implement**

`Form::handle` and `Form::paste` offer the event to the editor before anything else. Done sets the field's `edit` and `touched` and calls `revalidate`. A `DialogEnter` on the focused prompt opens the editor. In `on_dialog`, a left press inside `editor_text_area` calls `click`, the wheel anywhere calls `wheel(up, WHEEL_LINES)`, and other presses go on to `keys_at`. `record_field` adds `DialogEnter` for a prompt. `Field::height` is `min(rows, 4)`, plus 1 when there are more. The preview has no terminal cursor, and `▌` marks its focus as before. Remove `NEWLINE_KEY` from the form footer.

- [ ] **Step 4: Run the suite and review the changed snapshots**

Run: `cargo test -p duohive-tui`
Expected: PASS. Only `prompt_two_rows_100x30` may change among the existing form snapshots, since one-row prompts look as before.

- [ ] **Step 5: Commit** `feat(tui): edit a form's prompt in the full-height editor`

### Task PE.7: Give work on the shared editor

**Files:**
- Modify: `crates/duohive-tui/src/forms/give_work.rs`, `crates/duohive-tui/src/input/give_work.rs`, `crates/duohive-tui/src/input/mouse.rs` (`on_dialog`), `crates/duohive-tui/src/input.rs` (the `↑↓` special case, `paste`), `crates/duohive-tui/src/render/give_work.rs` (remove `wrap_task`, `wrap_line`, `MAX_TASK_ROWS`)
- Test: `forms/tests/give_work.rs`, `render/give_work_tests.rs`, `input/mouse_tests.rs`

**Interfaces:**
- Consumes: `TextEditor`, `draw_text`, `new_line_label`.
- Produces:
  - `pub task: TextEditor` and `pub screen: Rect` on `GiveWork` (`screen` set from `UiModel::screen` before each event, as on `Form`)
  - `pub(crate) fn task_area(screen: Rect, g: &GiveWork) -> Rect` in `render/give_work.rs`: the text's cells, `min(total_rows, what the screen leaves)` tall and at least 1; input and drawing both use it

- [ ] **Step 1: Write the failing tests**

- `the_box_grows_with_the_task_and_the_run_row_stays`: a 10-line task at 100×30 shows all ten lines, the Run row and the hint; a 60-line task at 80×24 shows the last lines, the Run row and the hint, and the frame is inside the screen.
- `enter_gives_and_the_new_line_key_adds_a_line`: `a`, `NewLine`, `b`, `DialogEnter` sends the task `a\nb`.
- `arrows_move_between_the_tasks_lines`: in a two-line task `Up` moves the cursor and the focus stays on Task; a second `Up` does nothing.
- `arrows_pick_an_agent_only_in_goes_to`: for a role with two free agents, `Up`/`Down` in the task leave `pick` alone and the row says `tab to pick another`; after `Tab` they change it and the row says `↑↓ pick another`.
- `the_task_survives_a_change_of_state`: a 10-line task with the cursor on line 3: after `sync` and after `follow_role`, `text()` and `shown(..)` are the same.
- `pasting_a_page_keeps_its_lines`: a paste with `\r\n` and tabs gives `\n` and spaces.
- `a_click_in_the_task_moves_the_cursor` (from Run focus it also focuses the task) and `the_wheel_scrolls_a_long_task`.
- `give_work_at_every_size`: widths 1 to 100 and heights 1 to 30 draw and take `Up`, `PageDown` and a click without a panic.

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p duohive-tui give_work`
Expected: compile errors, then FAIL.

- [ ] **Step 3: Implement**

`GiveWork::handle` keeps `esc`, `enter`, `tab` and `shift+tab`, sends `↑↓` to `step_pick` only with `GiveFocus::Pick`, and gives everything else to the task when it has focus. The word-boundary and wide-character tests of `wrap_task` move to `line_edit/tests.rs` where `wrap` does not already have them; the rest go with the function.

- [ ] **Step 4: Run them, and read the changed Give work snapshots against UI §4.5**

Run: `cargo test -p duohive-tui give_work`
Expected: PASS. In short-task snapshots only the hint, the `Goes to` hint and the box's fill may change.

- [ ] **Step 5: Commit** `feat(tui): write Give work tasks in the shared editor`

### Task PE.8: The first-run Role prompt

**Files:**
- Modify: `crates/duohive-tui/src/first_run/{mod,steps}.rs`, `crates/duohive-tui/src/render/first_run.rs`, `crates/duohive-tui/src/input.rs` (`paste`), `crates/duohive-tui/src/input/mouse.rs`
- Test: `crates/duohive-tui/src/first_run/prompt_tests.rs` (new; `tests.rs` is over 800 lines)

**Interfaces:**
- Consumes: `PromptEditor`, `editor_layout`, `render::prompt_editor::draw`.
- Produces: `pub editor: Option<PromptEditor>` on `FirstRun`, titled `Role prompt · Generalist`, with no stacked prompts.

- [ ] **Step 1: Write the failing tests**

- `enter_on_the_role_prompt_opens_the_editor`, and a click on the row does too.
- `done_returns_to_step_three_with_the_text`: a two-line prompt ends up, line break included, in the `TemplateInput` that Create sends.
- `esc_in_the_editor_stays_on_step_three`: it neither goes back a step nor asks to quit.
- `typing_on_the_row_changes_nothing`, and `the_row_shows_the_first_line` with `↵` for the break.
- `q_and_ctrl_c_in_the_editor_do_not_quit`.

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p duohive-tui first_run`
Expected: FAIL.

- [ ] **Step 3: Implement.** `first_run::map_key` uses PE.6's `editor_key` while the editor is open.

- [ ] **Step 4: Run them to see them pass**

Run: `cargo test -p duohive-tui first_run`
Expected: PASS.

- [ ] **Step 5: Commit** `feat(tui): edit the first-run role prompt in the prompt editor`

### Task PE.9: Docs and the hand check

**Files:**
- Modify: `CHANGELOG.md`; `docs/plans/v1-traceability.md`; `docs/plans/status.md`; this plan's `State`

- [ ] **Step 1: Docs.** Under `[Unreleased]`: *Added*, `shift+enter` adds a line in the prompt editor, Give work, the chat and an agent's own input box, rebindable as `new_line`, with `alt+enter` still working everywhere; *Changed*, prompts open in a full-height editor, the Give work box grows with the task, and `↑↓` in it move between lines, so a role's agent is picked from "Goes to". In the traceability table, a row for the PRD's text-editor line with tasks PE.1 to PE.8, and the arrow-key clause removed from the DSP row. Set `State` and the status row to **Built**.
- [ ] **Step 2: Gate.** Run `make check` and `scripts/check-docs.sh`. Expected: both pass. Commit `docs: record the text editor as built`.
- [ ] **Step 3: Hand check by the author (not an agent),** in iTerm2 at 80×24 and 160×48: write a 30-line prompt, resize while editing, paste a page of text, move by word, scroll with the touchpad, cancel once and save once, then read the prompt in `org.toml`; give a five-line task with `shift+enter`; rebind New line and use it; type a two-line message with `shift+enter` to a running Claude Code and OpenCode agent, and to Duo; open `org.toml` with `o` and come back, then `shift+enter` again; in macOS Terminal, check that the hints say `alt+enter`.

### Task PE.10: The prompt box inside the form

**Files:**
- Create: `render/text_box.rs`, `render/form_layout.rs` (`Row`, `rows` and `groups` move there from `render/form.rs`), `forms/prompt.rs`, `render/form_prompt_tests.rs` (all under `crates/duohive-tui/src/`)
- Modify: `text_editor.rs`, `forms/{mod,field,agent,role,org}.rs`, `render/{form,header,mod}.rs`, `input.rs`, `input/mouse.rs`
- Delete: `forms/prompt_editor.rs`, `render/prompt_editor.rs` and their tests and snapshots (PE.12 removes the last use)
- Test: `forms/tests/prompt.rs`

**Interfaces:**
- Produces:
  - `render::text_box::{MIN_ROWS = 3, FOCUSED_ROWS = 10, TextBox, text_area(frame: Rect) -> Rect, draw(..) -> Option<Position>}`
  - `TextEditor::{at_rest(area) -> Shown, click_at_rest(at, area), on_first_row(cells) -> bool, on_last_row(cells) -> bool}`
  - `Field.editor: TextEditor` and `Field.opened: String` (a prompt's text now and when the form opened); `Form.asking: bool`
  - `render::prompt_area(screen: Rect, f: &Form) -> Option<Rect>`

- [ ] **Step 1: Write the failing tests**

- `typing_goes_straight_into_the_prompt`: typing, `enter`, the new-line key and a paste change the focused prompt, and `ctrl+s` saves it, line breaks included.
- `arrows_leave_the_prompt_at_its_ends`: `↑` on the first row focuses Worktrees and `↓` on the last Save; inside the text they move the cursor.
- `esc_asks_before_a_changed_prompt_is_dropped`, from any field and from Cancel; an unchanged one closes at once; only `y`, `n` and `esc` answer.
- `the_box_grows_then_scrolls`, and `a_small_window_keeps_ten_rows_and_the_buttons` at 80×24 with three stacked prompts and 30 lines.
- `the_fields_come_back_when_the_prompt_is_left`.
- `a_click_puts_the_cursor_in_the_text_from_any_field`, with an open popup over the box too (the popup takes the click), and `the_wheel_scrolls_the_focused_prompt`.
- `a_prompt_elsewhere_shows_its_start_and_counts_the_rest`.
- `forms_draw_at_every_size`: widths 1 to 100 and heights 1 to 30, every field focused, no panic and the cursor on the screen.
- The UI §4.4.1 mock-ups still follow (`follows_mock`).

- [ ] **Step 2: Run them to see them fail:** `cargo test -p duohive-tui --lib forms`
- [ ] **Step 3: Implement.** Expected after it: the same command passes.
- [ ] **Step 4: Read the changed form snapshots against UI §4.4.1, then commit** `feat(tui): write prompts inside their form`

### Task PE.11: Give work as the same form

**Files:**
- Modify: `forms/give_work.rs`, `render/{give_work,dialog,header}.rs`, `input.rs`, `input/mouse.rs`, `model.rs` (`ctrl+s to try again`)
- Test: `forms/tests/give_work.rs`, `forms/tests/give_work/task_editor.rs`, `render/give_work_tests.rs`

**Interfaces:**
- Consumes: `render::text_box`.
- Produces: `GiveFocus::{Task, Pick, Run, Give, Cancel}`; `GiveWork::{hint() -> String, give_label() -> &'static str}`.

- [ ] **Step 1: Write the failing tests**

- `enter_adds_a_line_and_ctrl_s_gives`; `enter` on Run moves on, on `Give work` gives and on `Cancel` cancels.
- `down_on_the_last_line_leaves_the_task` and `up_on_the_first_line_stays`.
- `the_buttons_and_the_run_choice_take_clicks`.
- `cancel_asks_like_esc`.
- `give_work_follows_the_mock_ups`: the five mock-ups of UI §4.5, row by row.

- [ ] **Step 2: Run them to see them fail:** `cargo test -p duohive-tui --lib give_work`
- [ ] **Step 3: Implement.** Expected after it: the same command passes.
- [ ] **Step 4: Commit** `feat(tui): make Give work look and work like a form`

### Task PE.12: The first-run Role prompt in its step

**Files:**
- Modify: `first_run/{mod,forms,steps}.rs`, `render/first_run.rs`, `input.rs`, `input/mouse.rs`
- Test: `first_run/prompt_tests.rs`

- [ ] **Step 1: Write the failing tests:** typing, pasting, `enter`, the arrows at the ends, a click from any field and the wheel work in the step; `ctrl+s` creates the org; `esc` goes back and the text is still there on return; `q` and `ctrl+c` do not quit; the step fits 80×24 with a 40-line prompt.
- [ ] **Step 2: Run them to see them fail:** `cargo test -p duohive-tui --lib first_run`
- [ ] **Step 3: Implement.** Expected after it: the same command passes, and nothing names `PromptEditor`.
- [ ] **Step 4: Commit** `feat(tui): write the first-run role prompt in its step`

### Task PE.13: Docs and the hand check

- [ ] **Step 1:** `CHANGELOG.md`, `v1-traceability.md`, `status.md` and this plan's `State`; run `make check` and `scripts/check-docs.sh`; commit `docs: record the inline text box as built`.
- [ ] **Step 2: Hand check by the author (not an agent),** in place of PE.9 step 3, in iTerm2 at 80×24 and 160×48: write a 30-line prompt in an agent's form, resize while writing, paste a page, move by word, scroll with the touchpad, leave the box with `tab` and with the arrows, cancel once and save once, then read `org.toml`; give a five-line task with `ctrl+s`, one with the button, and one to a role; rebind New line and use it; type a two-line message with `shift+enter` to a running Claude Code and OpenCode agent, and to Duo; open `org.toml` with `o` and come back, then `shift+enter` again; in macOS Terminal, check that the hints say `alt+enter`.

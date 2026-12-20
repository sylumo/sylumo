# sylumo component reference

This document is for **API users**: how to assemble a UI without reading the sources.
Import: `use sylumo::prelude::*;` (common types) or `use sylumo::widget::{...};`.

Theme: `Theme::util_dark()` (default) / `util_light()`. Phone factories: `util_dark_touch()` / `util_light_touch()` / `touch()`. Tokens: `Variant`, `ControlSize`, `Intent`, `TypeScale`, `Density`.
`Radius::UTIL` is **2px**; the default dark theme uses **6px**. Border **1px**, focus ring **2px**.

Live windows: [`examples.md`](examples.md). Desktop shell pattern: `examples/demo/src/desktop_app.rs`.

---

## Contents

1. [Text](#text)
2. [Buttons and input](#buttons-and-input)
3. [Choice and sliders](#choice-and-sliders)
4. [Layout](#layout)
5. [Feedback](#feedback)
6. [Navigation and chrome](#navigation-and-chrome)
7. [Data](#data)
8. [Pickers](#pickers)
9. [Overlays](#overlays)
10. [Shell / desktop](#shell--desktop)
11. [A11y and helpers](#a11y-and-helpers)
12. [Callbacks and ownership](#callbacks-and-ownership)
13. [Mobile](#mobile)

---

## Text

### `Text` / `Label`

Single-line text, or ellipsis. `Label` is an alias of `Text`.

```rust
Label::new("Hello")
    .scale(1.2)
    .color(Color::from_rgb(100, 110, 120))
    .ellipsis(true);

text.set_text("updated");
let s = text.text();
```

| Method                    | Purpose         |
| ------------------------- | --------------- |
| `new(content)`            | create          |
| `scale(f32)`              | size multiplier |
| `color(Color)`            | color           |
| `ellipsis(bool)`          | clip with `...` |
| `text()` / `set_text(..)` | read / write    |

Example: `ex_basics`.

### `Heading`

Heading on the `TypeScale`.

```rust
Heading::new("Settings").scale(TypeScale::Title);
```

`TypeScale`: `Caption` · `Body` · `Label` · `Title` · `Display`.

### `CodeBlock` / `InlineCode` / `Kbd`

```rust
CodeBlock::new("fn main() {}");
InlineCode::new("cargo run");
Kbd::new("Ctrl");
```

Example: `ex_text`.

### `EditableLabel`

Click to edit; Enter / blur commits.

```rust
EditableLabel::new("Rename me")
    .on_commit(|s, cx| { let _ = s; cx.request_redraw(); });
```

### `DescriptionList`

Key / value pairs.

```rust
DescriptionList::new([("Name", "sylumo"), ("Version", "0.1.0-alpha")])
    .key_width(120.0);
```

### `Icon` / `IconName`

```rust
Icon::new(IconName::Settings, 20.0).color(theme.accent);
```

Common names: `Check`, `Close`, `Search`, `Settings`, `Plus`, `Minus`, `Trash`, `Edit`, `ChevronDown`...  
Full list: `sylumo::widget::IconName`.

---

## Buttons and input

### `Button`

```rust
Button::new("Save")
    .variant(Variant::Primary)   // Primary | Secondary | Ghost | Danger | Link
    .size(ControlSize::Md)       // Sm=24 | Md=32 | Lg=40; Density::Touch raises each to ≥ 44
    .enabled(true)
    .on_click(|cx| cx.request_redraw());
```

Keyboard: **Enter / Space** (when focused). Example: `ex_controls`.

### `IconButton`

```rust
IconButton::new(IconName::Settings)
    .variant(Variant::Ghost)
    .on_click(|cx| cx.request_redraw());
```

### `Link`

```rust
Link::new("Docs").on_click(|cx| cx.request_redraw());
```

### `Checkbox`

```rust
Checkbox::new("Remember me")
    .checked(true)
    .on_change(|on, cx| { let _ = on; cx.request_redraw(); });

assert!(cb.is_checked());
cb.set_checked(false);
```

Keyboard: **Space**.

### `Toggle`

```rust
Toggle::new(true).on_change(|on, cx| { let _ = on; cx.request_redraw(); });
assert!(t.is_on());
```

### `Radio` / `RadioGroup`

```rust
RadioGroup::new()
    .option("Daily", "daily")
    .option("Weekly", "weekly")
    .selected(0)
    .on_change(|idx, value, cx| { let _ = (idx, value); cx.request_redraw(); });

let i = group.selection();
let v = group.selected_value();
```

### `TextInput`

Single-line input (Unicode, IME, undo). Password: `.password(true)`.

```rust
TextInput::new()
    .with_text("")
    .placeholder("Email")
    .password(false)
    .disabled(false)
    .error(false)
    .on_change(|s, cx| { let _ = s; cx.request_redraw(); })
    .on_submit(|s, cx| { let _ = s; cx.request_redraw(); });

let t = input.text();
input.set_text("...");
```

### `TextArea`

Multiline input (soft-wrap, scroll, IME).

```rust
TextArea::new()
    .rows(8)
    .placeholder("Notes...")
    .with_text("line 1\nline 2")
    .chrome(true)
    .on_change(|s, cx| { let _ = s; cx.request_redraw(); });
```

Example: `ex_textarea`.

### `SearchField`

```rust
SearchField::new()
    .placeholder("Search...")
    .on_change(|q, cx| { let _ = q; cx.request_redraw(); });
let q = field.query();
```

### `NumberInput`

```rust
NumberInput::new(13.0)
    .range(8.0, 32.0)
    .step(1.0)
    .on_change(|v, cx| { let _ = v; cx.request_redraw(); });
```

### `Form` / `FormField`

```rust
Form::new()
    .errors(["Email is required"])
    .disabled(false)
    .child(FormField::new("Name").help("Visible name").child(TextInput::new()))
    .child(FormField::new("Email").error("Required").child(TextInput::new()))
    .child(Button::new("Submit").variant(Variant::Primary))
    .on_submit(|cx| cx.request_redraw());
```

**Enter** inside the form fires `on_submit`. Example: `form`, `settings`.

---

## Choice and sliders

### `Select` / `ComboBox`

`ComboBox` is an alias of `Select`. The list is virtualized.

```rust
Select::new(["Alpha", "Beta", "Gamma"])
    .on_change(|idx, cx| { let _ = idx; cx.request_redraw(); });
let i = select.selected_index();
```

Keyboard: arrows / typeahead / Enter.

### `Slider`

```rust
Slider::new(0.4)
    .range(0.0, 1.0)
    .on_change(|v, cx| { let _ = v; cx.request_redraw(); });
let v = slider.value();
```

### `RangeSlider`

```rust
RangeSlider::new(0.2, 0.8)
    .range(0.0, 1.0)
    .on_change(|lo, hi, cx| { let _ = (lo, hi); cx.request_redraw(); });
```

### `ProgressBar` / `Spinner` / `Skeleton`

```rust
ProgressBar::new(0.55);          // 0.0..=1.0
pb.set_value(0.8);

Spinner::new(16.0);
Skeleton::new(240.0, 12.0);
```

---

## Layout

### `Column` / `Row`

```rust
Column::new()
    .gap(12.0)
    .align(Align::Start)
    .justify(Justify::Start)
    .child(Label::new("A"))
    .child(Label::new("B"));

Row::new().gap(8.0).rtl(false).child(Button::new("Ok"));
```

`add(&mut self, child)` adds a child dynamically.

### `Padding` / `Center` / `AlignBox` / `SizedBox`

```rust
Padding::all(16.0).child(...);
Padding::new(Insets::uniform(8.0)).child(...);

Center::new(Label::new("Hi"));
AlignBox::new(Align::End, child);

SizedBox::exact(400.0, 240.0).child(...);
SizedBox::new().width(200.0).height(40.0).child(...);
```

### `Stack` / `Grid` / `Expand` / `Flexible` / `Spacer`

```rust
Stack::new().child(bg).child(overlay);

Grid::new(3).gap(8.0).child(a).child(b).child(c);

Expand::new(child);                 // fills finite max constraints; unbounded axes keep the child size
Flexible::new(1.0, child);

Spacer::h(12.0);   // height
Spacer::w(8.0);    // width
Spacer::new();     // flex-grow
```

### `ScrollView`

```rust
ScrollView::new(Column::new().gap(8.0).child(...));
let offset = scroll.offset();
```

Wheel, drag, and finger pan scroll the view. A pan starts after 10 logical pixels of movement; a flick can fling on `Tick`. `List`, `Table`, and `TreeView` pan the same way.

Example: `scroll`.

### `SplitPane`

```rust
SplitPane::horizontal(left, right)
    .ratio(0.4)
    .ratio_limits(0.2, 0.8)
    .on_ratio_change(|r, cx| { let _ = r; cx.request_redraw(); });

SplitPane::vertical(top, bottom).ratio(0.7);
```

Example: `ex_split`.

### `Card` / `Panel` / `Section` / `Accordion`

```rust
Card::new().padding(Insets::uniform(12.0)).child(...);
Panel::new().child(...);
Section::new("Advanced").child(...);

Accordion::new()
    .section("Details", Label::new("..."))
    .section("More", Label::new("..."));
```

Example: `ex_layout`.

### `ColoredBox` / `Empty` / `Separator` / `Image`

```rust
ColoredBox::new(Color::from_rgb(59, 130, 246)).with_size(Size::new(40.0, 40.0));
Empty::new();
Separator::horizontal();
Separator::vertical();

Image::rgba(w, h, pixels);
// Image::png(bytes)? / Image::jpeg(bytes)? / Image::decode(bytes)?  - features png/jpeg
```

Example: `ex_image`.

---

## Feedback

### `Badge` / `Tag` / `Chip` / `Avatar`

```rust
Badge::new("12").intent(Intent::Accent);  // Neutral|Accent|Danger|Success|Warning
Tag::new("beta");
Chip::new("filter").on_remove(|cx| cx.request_redraw());
Avatar::new("Ada Lovelace", 32.0);
```

### `Banner` / `Callout` / `InlineAlert`

```rust
Banner::new("Deploy at 09:00").intent(Intent::Warning).on_dismiss(|cx| cx.request_redraw());
Callout::new("Tip", "Press Ctrl+K").intent(Intent::Accent);
InlineAlert::new("Saved").intent(Intent::Success);
```

### `EmptyState` / `Tooltip` / `Stat`

```rust
EmptyState::new("No results", "Try another filter")
    .action(Button::new("Clear"));

Tooltip::new("Save", Button::new("Save"));
Stat::new("Requests", "12.4k");
stat.set_value("13k");
```

Example: `ex_feedback`.

### `Toast` / `ToastQueue`

Ephemeral toasts (screen corner). The owner must `push` and place `ToastQueue` in the tree.

```rust
let mut q = ToastQueue::new();
q.push(Toast::new("Saved").intent(Intent::Success));
```

Example: `ex_toast`.

### `Notification` / `NotificationCenter`

Persistent notifications (up to 20).

```rust
let mut nc = NotificationCenter::new();
nc.set_open(true);
nc.push(Notification::new("Build done", "exit 0"));
nc.dismiss(id);
nc.clear();
```

---

## Navigation and chrome

### `Breadcrumbs` / `Stepper` / `Pagination` / `Tabs`

```rust
Breadcrumbs::new(["App", "Settings", "Profile"])
    .on_select(|i, cx| { let _ = i; cx.request_redraw(); });

Stepper::new(["Account", "Plan", "Confirm"]).current(1);

Pagination::new(2, 10).on_change(|page, cx| { let _ = page; cx.request_redraw(); });

Tabs::new()
    .tab("One", Label::new("..."))
    .tab("Two", Label::new("..."))
    .selected(0)
    .closable(true)
    .on_change(|i, cx| { let _ = i; cx.request_redraw(); })
    .on_close(|i, cx| { let _ = (i, cx); true }); // false = veto close
```

Example: `ex_tabs`, `ex_chrome`.

### `Sidebar` / `NavList` / `NavItem`

```rust
Sidebar::new(200.0).child(
    NavList::new()
        .item(NavItem::new("General").selected(true).on_activate(|cx| cx.request_redraw()))
        .item(NavItem::new("Privacy")),
);
```

Example: `settings`.

### `Toolbar` / `AppBar` / `StatusBar`

```rust
AppBar::new("sylumo")
    .on_back(|cx| cx.request_redraw())
    .action(IconButton::new(IconName::Settings));
// The leading back control fires `on_back`. System `Event::Back` stays with `Router`.

let mut nav = BottomNav::new(["Home", "About"]).on_select(|i, cx| {
    let _ = i;
    cx.request_redraw();
});
nav.set_index(0); // highlight without firing `on_select`

Toolbar::new().gap(8.0).child(Button::new("New")).child(Button::new("Open"));

StatusBar::new("Ready").progress(0.4);
status.set_message("Saved");
status.set_progress(Some(1.0));
```

### `ListTile`

```rust
ListTile::new("Title", "Subtitle")
    .trailing(Badge::new("3"))
    .on_tap(|cx| cx.request_redraw());
```

---

## Data

### `List`

Virtualized list (10k+ rows is fine).

```rust
List::new((1..=200).map(|i| format!("Item {i}")))
    .row_height(22.0)
    .on_select(|i, cx| { let _ = i; cx.request_redraw(); })
    .on_activate(|i, cx| { let _ = i; cx.request_redraw(); });

// Sections + sticky headers:
List::sections([("Today", vec!["a".into(), "b".into()])]).sticky_headers(true);
```

Keyboard: ↑↓ Home/End PgUp/PgDn, Enter. Example: `list_menu`.

### `Table`

Rows are `Vec<Vec<String>>`. Sort by header click, column resize, multi-select, Ctrl+C -> TSV.

```rust
Table::new(["Name", "Role"])
    .rows(vec![
        vec!["Ada".into(), "Engineer".into()],
        vec!["Grace".into(), "Admiral".into()],
    ])
    .multi_select(true)
    .on_select(|row, cx| { let _ = row; cx.request_redraw(); })
    .on_activate(|row, cx| { let _ = row; cx.request_redraw(); });
```

Example: `table_demo`.

### `DataTable<T>`

Typed rows on top of `Table`.

```rust
struct Host { name: String, load: f32 }

DataTable::new()
    .column("Host", |h: &Host| h.name.clone())
    .numeric_column("Load", |h: &Host| format!("{:.2}", h.load))
    .items(hosts)
    .multi_select(true)
    .on_activate(|h, cx| { let _ = h; cx.request_redraw(); });
```

Example: `ex_data_table`.

### `TreeView` / `TreeNode`

```rust
let roots = vec![
    TreeNode::branch("src", vec![TreeNode::leaf("lib.rs")]),
    TreeNode::lazy("huge"),
];

TreeView::new(roots)
    .multi_select(true)
    .lazy(|path| { /* load children for path */ vec![TreeNode::leaf("child")] })
    .on_select(|path, cx| { let _ = path; cx.request_redraw(); });
```

Keyboard: Left/Right/Enter expand; Ctrl/Shift multi; Ctrl+A; Ctrl+C. Example: `ex_tree`.

---

## Pickers

### `DatePicker` / `TimePicker`

```rust
DatePicker::new(2026, 11, 15)
    .locale(Locale::new("ru"))
    .on_date_change(|y, m, d, cx| { let _ = (y, m, d); cx.request_redraw(); });

TimePicker::new(9, 30)
    .on_change(|h, m, cx| { let _ = (h, m); cx.request_redraw(); });
```

### `ColorPicker` / `ColorSwatch`

```rust
ColorSwatch::new(Color::from_rgb(37, 99, 235))
    .on_pick(|c, cx| { let _ = c; cx.request_redraw(); });

ColorPicker::new("#2563EB")
    .on_change(|c, cx| { let _ = c; cx.request_redraw(); });
```

### `FilePicker` / `DropZone`

```rust
FilePicker::new("Choose...")
    .suggestions(["./Cargo.toml", "/tmp/a.txt"])
    .on_path(|p, cx| { let _ = p; cx.request_redraw(); });

DropZone::new("Drop a path").on_drop(|p, cx| { let _ = p; cx.request_redraw(); });
// Enter / click opens the native file dialog; DropZone also accepts Event::Drop paths.
// Desktop returns the path immediately. Android / iOS pickers finish later as `Event::FileDialog`.
// Android opens `ACTION_OPEN_DOCUMENT_TREE` and returns the tree URI. iOS opens a folder document picker and returns the folder path. Both finish later as `Event::FileDialog`.
```

Example: `ex_pickers`.

---

## Overlays

### `Dialog` / `DialogAction`

```rust
Dialog::new("Confirm")
    .body(Label::new("Delete this item?"))
    .modal(true)
    .open(false)
    .actions(vec![
        DialogAction::new("Cancel"),
        DialogAction::new("Delete").primary(true),
    ])
    .on_ok(|cx| cx.request_redraw())
    .on_cancel(|cx| cx.request_redraw());

dialog.set_open(true);
```

**Enter** - default/primary action; **Escape** or **`Event::Back`** - cancel. On a window narrower than 420 the panel uses nearly the full width. Example: `dialog`.

### `Menu` / `MenuItem` / `ContextMenu`

```rust
ContextMenu::new(
    list,
    vec![
        MenuItem::action("Open"),
        MenuItem::action("Rename"),
        MenuItem::sep(),
        MenuItem::action("Delete").disabled(),
    ],
)
.on_select(|idx, cx| { let _ = idx; cx.request_redraw(); });
```

Example: `list_menu`.

### `MenuBar` / `MenuBarItem`

```rust
MenuBar::new()
    .menu("File", vec![
        MenuBarItem::new("New").accel("Ctrl+N").action(1),
        MenuBarItem::new("Recent").submenu(vec![
            MenuBarItem::new("a.txt").action(10),
        ]),
        MenuBarItem::new("Quit").accel("Ctrl+Q").action(3),
    ])
    .on_action(|id, cx| {
        if id == 3 { cx.quit_app(); }
        cx.request_redraw();
    });
```

**F10** opens the first menu. Example: `ex_menubar`.

### `CommandPalette`

```rust
CommandPalette::new(["Open", "Save", "Quit"])
    .open(false)
    .on_run(|idx, cx| { let _ = idx; cx.request_redraw(); });

palette.set_open(true);
```

Example: `ex_command_palette`.

### `Tooltip`

See [Feedback](#feedback).

---

## Shell / desktop

### `Router`

Named pages; one is active.

```rust
Router::new("home")
    .page("home", home_page)
    .page("settings", settings_page)
    .on_navigate(|name, cx| { let _ = name; cx.request_redraw(); });

router.navigate("settings", cx);
router.set_active("home");
let a = router.active();
// `Event::Back` pops the history stack when the active page ignores the event.
```

Example: `ex_router`, `desktop_app`.

### `WindowChrome`

Client-side title bar (for undecorated / in-window panels).

```rust
WindowChrome::new("Document")
    .closable(true)
    .on_close(|cx| cx.quit_app())
    .action(Button::new("Share"))
    .content(Padding::all(16.0).child(Label::new("...")));
```

Example: `ex_window_chrome`.

### `Selection`

Not a widget: a multi-select model for Table/Tree when you write your own data view.

```rust
let mut sel = Selection::new();
sel.click(row, mods, /* multi */ true);
sel.select_all(n);
assert!(sel.contains(3));
```

---

## A11y and helpers

### `Semantics` / `Role`

```rust
Semantics::new(Role::Button, "Save")
    .with_value("ready")
    .disabled(false)
    .checked(Some(true))
    .with_state("busy");
```

Tree: `A11yTree::from_root(&root)` after layout. JSON dump does not need the `a11y` feature. See [the book](book.md#4-accessibility).

### `TextEdit` / `VisualLine` / `wrap_ranges`

Editor core (not a Widget), shared by `TextInput`/`TextArea`. Usually unused from outside.

### `Intent` / `Variant` / `ControlSize` / `TypeScale` / `Density`

| Token         | Values                                        |
| ------------- | --------------------------------------------- |
| `Intent`      | Neutral, Accent, Danger, Success, Warning     |
| `Variant`     | Primary, Secondary, Ghost, Danger, Link       |
| `ControlSize` | Sm (24), Md (32), Lg (40); Touch density ≥ 44 |
| `TypeScale`   | Caption, Body, Label, Title, Display          |
| `Density`     | Compact, Comfortable, Touch                   |

---

## Callbacks and ownership

A callback **cannot** borrow the widget that owns it. Pattern:

```rust
use std::cell::RefCell;
use std::rc::Rc;

struct Intents { open_dialog: bool }
let intents = Rc::new(RefCell::new(Intents { open_dialog: false }));

let i = intents.clone();
let btn = Button::new("Open").on_click(move |_cx| {
    i.borrow_mut().open_dialog = true;
});

// In the root Widget::event, after children:
if intents.borrow_mut().open_dialog {
    self.dialog.set_open(true);
    intents.borrow_mut().open_dialog = false;
    cx.request_redraw();
}
```

Reference: `examples/demo/src/desktop_app.rs`.

Focus: widgets call `cx.register_focusable(id)` themselves; click or Tab grants focus. Keyboard events arrive only while focused.

Redraw: `cx.request_redraw()` after a state change.

---

## Mobile

### `SafeArea` / `KeyboardAvoiding`

```rust
SafeArea::new(
    KeyboardAvoiding::new(Column::new().child(Label::new("Phone"))),
);
```

`SafeArea` pads the child by `LayoutCx::safe_insets` (plus optional `extra`). `KeyboardAvoiding` shrinks the child from the bottom by `ime_insets.bottom`. Wrap a phone root in both.

### `BottomNav`

```rust
BottomNav::from_items([
    BottomNavItem::new("Home").icon(IconName::Home),
    BottomNavItem::new("About").icon(IconName::Settings),
])
.selected(0)
.on_select(|i, cx| { let _ = i; cx.request_redraw(); });
```

`BottomNav::new(["Home", "About"])` still builds label-only destinations. An icon paints above the label when it is not `IconName::None`. After `Router` handles `Event::Back`, call `set_index` so the highlight follows `router.active()`.

### `Drawer`

```rust
Drawer::new(Column::new().child(Label::new("Menu")))
    .open(false)
    .on_close(|cx| cx.request_redraw());
```

The panel sits on the left over a scrim. A scrim tap, `Event::Back`, or Escape closes it.

### `RefreshView`

```rust
RefreshView::new(ScrollView::new(list)).on_refresh(|cx| {
    cx.request_redraw();
});
```

A downward pull past 64 logical pixels fires `on_refresh`. The header shows Pull / Release / Refreshing and clears after a short tick.

See [`examples/demo/src/mobile.rs`](../examples/demo/src/mobile.rs), [`examples/demo/android`](../examples/demo/android/), [`examples/demo/ios`](../examples/demo/ios/), and [`examples.md`](examples.md#mobile).

## Example -> components

| Example                                                                    | What to look at                                                                 |
| -------------------------------------------------------------------------- | ------------------------------------------------------------------------------- |
| `ex_basics`                                                                | Label, Heading, Icon, Avatar, Badge, Tag, Chip, Link                            |
| `ex_controls`                                                              | Button, Checkbox, Toggle, Radio, Slider, Select, TextInput                      |
| `ex_feedback`                                                              | Banner, Callout, EmptyState, Tooltip, Stat, Skeleton                            |
| `ex_layout`                                                                | Grid, Stack, Card, Panel, Accordion, Expand                                     |
| `ex_text`                                                                  | CodeBlock, Kbd, EditableLabel, DescriptionList                                  |
| `ex_chrome`                                                                | AppBar, Toolbar, StatusBar, Sidebar, Breadcrumbs                                |
| `ex_tree` / `ex_data_table` / `ex_split` / `ex_tabs`                       | same-named widgets                                                              |
| `ex_menubar` / `ex_command_palette` / `ex_pickers`                         | menus / palette / pickers                                                       |
| `ex_textarea` / `ex_window_chrome` / `ex_router` / `ex_image` / `ex_toast` | ...                                                                             |
| `desktop_app`                                                              | full shell                                                                      |
| `mobile_hello`                                                             | SafeArea, AppBar, Drawer, Router, BottomNav, RefreshView, TextInput, ScrollView |

Full run list: [`examples.md`](examples.md).

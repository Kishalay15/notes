mod storage;
mod update;
use notey_core::shown::{Button, Edited, Shown, Styles, active, press, show, type_into};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::ops::Range;

slint::slint! {
    #[edition = "1.19"]
    import { Date, DatePickerPopup, Palette, ScrollView } from "std-widgets.slint";
    import "../assets/fonts/pixelify.ttf";
    import "../assets/fonts/jetbrains_mono.ttf";
    import "../assets/fonts/jetbrains_mono_bold.ttf";
    global Theme {
        // Follows the system until the user picks a theme.
        in-out property <bool> dark: Palette.color-scheme != ColorScheme.light;
        out property <color> on-primary: dark ? #1d2021 : #fbf1c7;
        out property <color> workspace: dark ? #1d2021 : #fbf1c7;
        out property <color> paper: dark ? #141617 : #f9f5d7;
        out property <color> strip: dark ? #282828 : #f2e5bc;
        out property <color> button: dark ? #32302f : #f9f5d7;
        out property <color> ink: dark ? #ebdbb2 : #282828;
        out property <color> support: dark ? #d5c4a1 : #504945;
        out property <color> primary: dark ? #fabd2f : #af3a03;
        out property <color> hover: dark ? #d79921 : #b57614;
        out property <color> selected: dark ? #3c3836 : #ebdbb2;
        out property <color> on-selected: dark ? #fabd2f : #282828;
        out property <color> outline: dark ? #928374 : #7c6f64;
        out property <color> line: dark ? #504945 : #bdae93;
        out property <color> error: dark ? #fb4934 : #9d0006;
        out property <color> error-container: dark ? #3c1f1e : #f4d6cc;
        out property <color> success: dark ? #83a598 : #427b58;
    }
    component Label inherits Text {
        color: Theme.ink; font-family: "Pixelify Sans"; font-size: 16px; font-weight: 600; vertical-alignment: center;
    }
    component TaskBox inherits Rectangle {
        in property <bool> checked;
        in property <bool> enabled;
        in property <string> label;
        callback toggled();
        width: 24px; height: 24px;
        accessible-role: checkbox;
        accessible-label: label;
        accessible-checkable: true;
        accessible-checked: checked;
        accessible-enabled: enabled;
        accessible-action-default => { if root.enabled { root.toggled(); } }
        border-radius: 2px; border-width: 2px;
        border-color: keys.has-focus ? Theme.primary : Theme.outline;
        background: Theme.strip;
        forward-focus: keys;
        keys := FocusScope {
            enabled: root.enabled;
            key-pressed(e) => {
                if e.text == Key.Return || e.text == " " { root.toggled(); return accept; }
                return reject;
            }
        }
        if checked: Path {
            width: 16px; height: 12px; x: 4px; y: 6px; viewbox-width: 14; viewbox-height: 10;
            commands: "M 1 5 L 5 9 L 13 1"; stroke: Theme.ink; stroke-width: 3px;
        }
        // Reaches past the 24px box to keep a 44px target.
        TouchArea { x: -10px; y: -10px; width: 44px; height: 44px; enabled: root.enabled; clicked => { root.toggled(); } }
    }
    component EntryField inherits Rectangle {
        in-out property <string> text;
        in property <string> hint;
        in property <bool> search;
        in property <length> end-space: 12px;
        in property <bool> enabled: true;
        callback key(KeyEvent) -> EventResult;
        callback edited(string);
        height: 48px; horizontal-stretch: 1;
        background: Theme.paper; border-radius: 4px; border-width: 2px;
        border-color: input.has-focus ? Theme.primary : Theme.outline;
        forward-focus: input;
        if search: Image { x: 12px; width: 24px; source: @image-url("../assets/icons/icon_search.svg"); colorize: Theme.support; image-fit: contain; }
        if text == "": Text { x: input.x; width: input.width; text: root.hint; overflow: elide; color: Theme.support; vertical-alignment: center; }
        input := TextInput {
            x: root.search ? 48px : 12px; width: parent.width - self.x - root.end-space; height: parent.height;
            vertical-alignment: center; enabled: root.enabled; single-line: true;
            accessible-label: root.hint; color: Theme.ink; text <=> root.text;
            key-pressed(e) => { root.key(e) }
            edited => { root.edited(self.text); }
        }
    }
    component Action inherits Rectangle {
        in property <string> label;
        in property <string> font-family: "Pixelify Sans";
        in property <image> glyph;
        in property <bool> enabled: true;
        in property <bool> icon-only;
        in property <bool> selected;
        // The icon sits above a small label.
        in property <bool> stacked;
        in property <bool> primary;
        in property <bool> danger;
        callback clicked();
        accessible-role: button;
        accessible-label: label;
        accessible-checkable: root.stacked;
        accessible-checked: root.selected;
        accessible-action-default => { if root.enabled { root.clicked(); } }
        forward-focus: keys;
        keys := FocusScope {
            enabled: root.enabled;
            key-pressed(e) => {
                if e.text == Key.Return || e.text == " " { root.clicked(); return accept; }
                return reject;
            }
        }
        height: 44px;
        border-radius: 4px;
        border-width: 2px;
        border-color: !enabled ? Theme.line : primary && keys.has-focus ? Theme.ink : keys.has-focus || selected || primary ? Theme.primary : Theme.outline;
        background: !enabled ? Theme.button : primary ? (hit.has-hover ? Theme.hover : Theme.primary) : danger ? (hit.has-hover ? Theme.error-container : Theme.paper) : selected || hit.has-hover ? Theme.selected : Theme.button;
        property <color> ink: !enabled ? Theme.support : primary ? Theme.on-primary : danger ? Theme.error : selected ? Theme.on-selected : Theme.ink;
        if root.stacked: VerticalLayout {
            alignment: center; spacing: 2px;
            Image { source: root.glyph; height: 20px; colorize: root.ink; image-fit: contain; }
            Text { text: root.label; color: root.ink; font-family: root.font-family; font-size: 12px; horizontal-alignment: center; }
        }
        HorizontalLayout {
            visible: !root.stacked;
            padding-left: 16px; padding-right: 16px; spacing: 8px;
            Image { source: root.glyph; width: 20px; colorize: root.ink; image-fit: contain; }
            if !root.icon-only: Label { text: root.label; color: root.ink; font-family: root.font-family; }
        }
        hit := TouchArea { enabled: root.enabled; clicked => { root.clicked(); } }
    }
    component Tool inherits Action { stacked: true; width: 68px; }
    // Scrolls an item into view when the keyboard reaches it.
    component Page inherits ScrollView {
        vertical-stretch: 1;
        public function reveal(top: length, height: length) {
            if top < root.absolute-position.y { root.content-y += root.absolute-position.y - top; }
            else if top + height > root.absolute-position.y + root.visible-height {
                root.content-y -= top + height - root.absolute-position.y - root.visible-height;
            }
        }
    }
    export struct NoteItem { id: string, heading: string, excerpt: string, date: string }
    // `content` is `source` without its Markdown symbols.
    export struct Line { content: string, source: string, words: int, task: bool, done: bool, heading: bool }
    export struct Look { set: bool, bold: bool, italic: bool, strike: bool, code: bool, link: string }
    // What the buttons show for the caret.
    export struct Active { line: string, look: Look, move-in: bool, move-out: bool }
    // Kept apart from the rows: these shift on every key, and a changed row is laid out again.
    export struct Span { start: int, end: int, marker: int }
    export component StartupError inherits Window {
        in property <string> message;
        callback close();
        title: "Notey";
        icon: @image-url("../assets/logo.png");
        background: Theme.workspace;
        default-font-family: "JetBrains Mono";
        preferred-width: 520px;
        VerticalLayout { padding: 24px; spacing: 16px; alignment: center;
            Label { text: "Notey could not open"; font-size: 24px; color: Theme.primary; }
            Text { text: root.message; color: Theme.ink; font-size: 16px; wrap: word-wrap; }
            HorizontalLayout { alignment: end; Action { label: "Close"; glyph: @image-url("../assets/icons/icon_back.svg"); clicked => { root.close(); } } }
        }
    }
    export component Editor inherits Window {
        title: "Notey";
        in-out property <bool> dark <=> Theme.dark;
        callback toggle-theme();
        callback closing();
        // Zero while closed. Each Ctrl+F adds one, which focuses the box again.
        in-out property <int> finding;
        in-out property <string> needle;
        in-out property <int> match;
        in-out property <string> matches;
        in-out property <int> found-row: -1;
        callback find(int);
        callback end-find();
        in property <string> theme-error;
        preferred-width: 1060px;
        preferred-height: 700px;
        min-width: 680px;
        min-height: 360px;
        background: Theme.workspace;
        in property <string> note-id;
        in property <string> notice;
        in property <int> notices;
        property <bool> details;
        in property <bool> busy;
        in property <bool> listing;
        in property <bool> in-trash;
        in-out property <string> confirm-delete-id;
        in-out property <bool> confirm-empty;
        in property <bool> searching;
        in-out property <string> query;
        pure callback today() -> Date;
        // The calendar either finds notes by day or changes the open note's day.
        property <bool> finding-day;
        property <Date> picked-from;
        function pick-day(find: bool) {
            // The calendar follows the system theme unless told about the user's choice.
            if root.dark != (Palette.color-scheme != ColorScheme.light) {
                Palette.color-scheme = root.dark ? ColorScheme.dark : ColorScheme.light;
            }
            root.finding-day = find;
            root.picked-from = find ? root.today() : root.day-date;
            calendar.show();
        }
        in-out property <bool> files;
        in property <[NoteItem]> notes;
        in-out property <string> heading;
        callback navigate(string);
        callback valid-title(string) -> bool;
        in property <string> edit-warning;
        changed heading => { root.queue-save(); }
        in-out property <string> body;
        in property <[Line]> rows;
        in property <[Span]> spans;
        in property <int> count;
        in property <string> rendered-source;
        in property <string> status: "Temporary sample";
        in property <bool> can-undo;
        in property <bool> can-redo;
        callback history-step(bool);
        callback format(int, int, int, string, bool) -> bool;
        in-out property <int> caret-row: -1;
        in-out property <int> caret-anchor;
        in-out property <int> caret;
        callback move-caret(int);
        // The last caret or selection in the note, in bytes of the body. -1 before there is one.
        in-out property <int> sel-from: -1;
        in-out property <int> sel-to;
        // How the next typed text looks, once a button has set it.
        in-out property <Look> typing;
        in property <Active> active;
        callback moved(int, int, int);
        callback tool(string, string) -> bool;
        in-out property <bool> linking;
        // A newer version, or nothing. The popup waits until nobody is writing.
        in property <string> update-version;
        in-out property <bool> update-asking;
        in-out property <bool> update-shown;
        in-out property <string> update-problem;
        // Below 0 when nothing is being downloaded.
        in-out property <float> update-progress: -1;
        in-out property <bool> update-installing;
        in property <string> update-note;
        // Whether everything typed is on the device.
        callback update-save() -> bool;
        callback update-now();
        callback update-later();
        callback update-cancel();
        changed update-shown => { if !root.update-shown { keys.focus(); } }
        // Waits a moment, so that a page opening just now does not take the keyboard from the popup.
        Timer { interval: 300ms; running: root.update-asking && !root.busy && (root.listing || !root.can-undo);
            triggered => { root.update-asking = false; root.update-shown = true; } }
        pure callback shown(string, bool) -> styled-text;
        // While held, clicks pass through the fields to the links below them.
        property <bool> ctrl;
        // Card that takes focus when the list appears.
        property <int> card: -1;
        // Above zero sends focus to the search box.
        property <int> seek;
        function app-key(event: KeyEvent) -> EventResult {
            if !event.modifiers.control || event.modifiers.alt || root.busy || root.note-id == "" { return reject; }
            if event.text == "z" || event.text == "Z" { root.history-step(event.modifiers.shift); return accept; }
            if event.text == "y" { root.history-step(true); return accept; }
            if event.text == "n" { root.navigate(""); return accept; }
            if event.text == "f" && !root.listing { root.finding += 1; return accept; }
            if event.text == Key.Tab {
                if root.listing { root.navigate(root.note-id); }
                else { root.card = 0; root.navigate("list"); }
                return accept;
            }
            if event.text == "k" || event.text == "p" {
                root.seek += 1;
                if !root.listing || root.in-trash { root.navigate("list"); }
                return accept;
            }
            return reject;
        }
        forward-focus: keys;
        changed note-id => { root.linking = false; root.finding = 0; root.found-row = -1; keys.focus(); }
        changed listing => {
            if !root.listing { root.seek = 0; }
            if root.seek == 0 && root.card < 0 { keys.focus(); }
        }
        changed notes => { if root.card >= 0 && root.notes.length == 0 { root.card = -1; keys.focus(); } }
        callback queue-save();
        callback flush-soon();
        callback refresh();
        callback toggle(int);
        changed body => { root.refresh(); root.queue-save(); }
        callback edit(int,string,int);
        in property <string> modified;
        // The day this note belongs to: stored form, shown form and the calendar's form.
        in property <string> day;
        in property <string> day-label;
        in property <Date> day-date;
        default-font-family: "JetBrains Mono";
        default-font-size: 16px;
        icon: @image-url("../assets/logo.png");
        calendar := DatePickerPopup {
            title: root.finding-day ? "Find notes by date" : "Note date"; date: root.picked-from; close-policy: close-on-click-outside;
            x: (root.width - self.width) / 2; y: max(0px, (root.height - self.height) / 2);
            canceled => { calendar.close(); }
            accepted(d) => {
                calendar.close();
                if root.finding-day {
                    root.query = d.day + " " + ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][d.month - 1] + " " + d.year;
                    root.navigate("search:" + root.query);
                    return;
                }
                root.navigate("date:" + d.year + (d.month < 10 ? "-0" : "-") + d.month + (d.day < 10 ? "-0" : "-") + d.day);
            }
        }
        keys := FocusScope {
        capture-key-pressed(e) => { if e.text == Key.Control { root.ctrl = true; } return reject; }
        capture-key-released(e) => { if e.text == Key.Control { root.ctrl = false; } return reject; }
        key-pressed(e) => { root.app-key(e) }
        VerticalLayout {
            x: 0px; y: 0px; width: root.width; height: root.height;
            spacing: 16px; padding-bottom: 16px;
            Rectangle {
                height: 62px; background: Theme.paper;
                Rectangle { y: 60px; height: 2px; background: Theme.line; }
                HorizontalLayout {
                    width: min(parent.width - 48px,1024px); x: (parent.width - self.width)/2;
                    padding-top: 8px; padding-bottom: 10px; spacing: 8px;
                    Image { source: @image-url("../assets/logo.png"); width: 32px; image-fit: contain; }
                    if root.width >= 800px: Label { text: "Notey_"; color: Theme.primary; font-size: 24px; }
                    Action { label: "All Notes"; glyph: @image-url("../assets/icons/icon_all_notes.svg"); selected: root.listing && !root.in-trash;
                        enabled: !root.busy; clicked => { root.navigate("list"); } }
                    Action { label: "Trash"; glyph: @image-url("../assets/icons/icon_trash.svg"); selected: root.listing && root.in-trash;
                        enabled: !root.busy; clicked => { root.navigate("trash"); } }
                    Rectangle { horizontal-stretch: 1; }
                    Action { label: Theme.dark ? "Light Mode" : "Dark Mode"; glyph: @image-url("../assets/icons/icon_theme.svg");
                        clicked => { root.toggle-theme(); } }
                    if root.listing && !root.in-trash: Action { label: "New Note"; glyph: @image-url("../assets/icons/icon_new_note.svg"); primary: true; enabled: !root.busy;
                        clicked => { root.navigate(""); } }
                }
            }
            VerticalLayout {
                width: min(root.width - 48px,768px); x: (root.width - self.width)/2;
                spacing: 16px;
                if root.edit-warning != "": Text { text: root.edit-warning; color: Theme.primary; }
                if root.theme-error != "": Text { text: root.theme-error; color: Theme.primary; wrap: word-wrap; }
                if root.notice != "": Action {
                    label: root.details ? "Hide details" : "Vault notices (" + root.notices + ") · View details";
                    glyph: @image-url("../assets/icons/icon_info.svg");
                    clicked => {root.details = !root.details;}
                }
                if root.notice != "" && root.details: ScrollView {
                    height: 96px; content-width: self.visible-width;
                    Text { text: root.notice; wrap: word-wrap; color: Theme.primary; }
                }
                if !root.listing: Rectangle {
                    background: Theme.strip; border-radius: 4px; border-width: 2px; border-color: Theme.line; height: 64px;
                    HorizontalLayout { padding: 10px; spacing: 8px;
                        Tool { label: "Heading"; glyph: @image-url("../assets/icons/icon_heading.svg"); selected: root.active.line == "heading"; enabled: !root.busy; clicked => { root.tool("heading", ""); } }
                        Tool { label: "Bullets"; glyph: @image-url("../assets/icons/icon_bullets.svg"); selected: root.active.line == "bullets"; enabled: !root.busy; clicked => { root.tool("bullets", ""); } }
                        Tool { label: "Numbers"; glyph: @image-url("../assets/icons/icon_numbers.svg"); selected: root.active.line == "numbers"; enabled: !root.busy; clicked => { root.tool("numbers", ""); } }
                        Tool { label: "Checklist"; glyph: @image-url("../assets/icons/icon_checklist.svg"); selected: root.active.line == "checklist"; enabled: !root.busy; clicked => { root.tool("checklist", ""); } }
                        Tool { label: "Bold"; glyph: @image-url("../assets/icons/icon_bold.svg"); selected: root.active.look.bold; enabled: !root.busy; clicked => { root.tool("bold", ""); } }
                        Tool { label: "Italic"; glyph: @image-url("../assets/icons/icon_italic.svg"); selected: root.active.look.italic; enabled: !root.busy; clicked => { root.tool("italic", ""); } }
                        Rectangle { width: 68px;
                            Tool { label: "More"; glyph: @image-url("../assets/icons/icon_more.svg"); enabled: !root.busy; clicked => { more.show(); } }
                            more := PopupWindow {
                                y: 50px; width: 220px; close-policy: close-on-click-outside;
                                Rectangle { background: Theme.paper; border-radius: 4px; border-width: 2px; border-color: Theme.line; }
                                VerticalLayout { padding: 8px; spacing: 4px;
                                    Action { label: "Quote"; selected: root.active.line == "quote"; enabled: true; glyph: @image-url("../assets/icons/icon_quote.svg"); clicked => { more.close(); root.tool("quote", ""); } }
                                    Action { label: "Crossed out"; selected: root.active.look.strike; enabled: true; glyph: @image-url("../assets/icons/icon_strike.svg"); clicked => { more.close(); root.tool("strike", ""); } }
                                    Action { label: "Link"; selected: root.active.look.link != ""; glyph: @image-url("../assets/icons/icon_link.svg"); clicked => { more.close(); root.linking = true; } }
                                    Action { label: "Dividing line"; selected: false; enabled: true; glyph: @image-url("../assets/icons/icon_divider.svg"); clicked => { more.close(); root.tool("divider", ""); } }
                                    Action { label: "Move in"; selected: false; enabled: root.active.move-in; glyph: @image-url("../assets/icons/icon_move_in.svg"); clicked => { more.close(); root.tool("in", ""); } }
                                    Action { label: "Move out"; selected: false; enabled: root.active.move-out; glyph: @image-url("../assets/icons/icon_move_out.svg"); clicked => { more.close(); root.tool("out", ""); } }
                                }
                            }
                        }
                        Rectangle { horizontal-stretch: 1; }
                        Action { label: "Move to Trash"; glyph: @image-url("../assets/icons/icon_trash.svg"); danger: true; enabled: !root.busy; icon-only: root.width < 800px;
                            clicked => { root.navigate("move:" + root.note-id); } }
                    }
                }
                if root.listing: HorizontalLayout {
                    spacing: 16px;
                    VerticalLayout {
                        horizontal-stretch: 1;
                        Label { color: Theme.primary; text: root.in-trash ? "Trash" : "All Notes"; font-size: 30px; }
                        Text { text: root.in-trash ? ">_ Restore any note below to put it back in All Notes." : ">_ Click any note below to open and edit it."; color: Theme.support; wrap: word-wrap; }
                    }
                    if !root.in-trash && root.update-version != "": Action { label: "Update"; primary: true; glyph: @image-url("../assets/icons/icon_update.svg");
                        clicked => { root.update-problem = ""; root.update-shown = true; } }
                    if !root.in-trash: Action { label: "Import or Save Backup"; glyph: @image-url("../assets/icons/icon_backup.svg"); clicked => { root.files = !root.files; } }
                    if root.in-trash && root.notes.length > 0: Action { label: "Empty Trash"; glyph: @image-url("../assets/icons/icon_trash.svg");
                        danger: true; enabled: !root.busy; clicked => { root.confirm-delete-id = ""; root.confirm-empty = true; } }
                }
                if root.listing && !root.in-trash && root.files: HorizontalLayout {
                spacing: 8px;
                path := EntryField { hint: "File path (.md, .txt, .json or new .zip)"; }
                Action {
                    glyph: @image-url("../assets/icons/icon_backup.svg"); label: "Import"; enabled: !root.busy && path.text != "";
                    clicked => { root.navigate("import:" + path.text); }
                }
                Action {
                    glyph: @image-url("../assets/icons/icon_note.svg"); label: "Current .md"; enabled: !root.busy && path.text != "";
                    clicked => { root.navigate("md:" + path.text); }
                }
                Action {
                    glyph: @image-url("../assets/icons/icon_export.svg"); label: "Export ZIP"; enabled: !root.busy && path.text != "";
                    clicked => { root.navigate("zip:" + path.text); }
                }
            }

                if root.listing && root.in-trash: Rectangle {
                    background: Theme.strip; border-radius: 4px; border-width: 2px; border-color: Theme.line;
                    HorizontalLayout { padding: 16px; spacing: 8px;
                        Image { source: @image-url("../assets/icons/icon_info.svg"); colorize: Theme.primary; width: 24px; image-fit: contain; }
                        Text { color: Theme.ink; text: "Notes in Trash are kept on this device for 30 days before being permanently removed."; wrap: word-wrap; }
                    }
                }
                if root.listing && root.in-trash && (root.confirm-empty || root.confirm-delete-id != ""): Rectangle {
                    background: Theme.paper; border-radius: 4px; border-width: 2px; border-color: Theme.error;
                    HorizontalLayout { padding: 16px; spacing: 8px;
                        Text {
                            horizontal-stretch: 1; vertical-alignment: center; wrap: word-wrap; color: Theme.ink;
                            text: root.confirm-empty
                                ? (root.notes.length == 1
                                    ? "Empty Trash? All 1 note in Trash will be permanently deleted. This can't be undone."
                                    : "Empty Trash? All " + root.notes.length + " notes in Trash will be permanently deleted. This can't be undone.")
                                : "Delete this note forever? This can't be undone.";
                        }
                        Action { label: "Cancel"; glyph: @image-url("../assets/icons/icon_back.svg");
                            enabled: !root.busy; clicked => { root.confirm-delete-id = ""; root.confirm-empty = false; } }
                        Action { label: root.confirm-empty ? "Empty Trash" : "Delete forever";
                            glyph: @image-url("../assets/icons/icon_trash.svg");
                            danger: true; enabled: !root.busy;
                            clicked => {
                                if root.confirm-empty { root.navigate("empty-trash"); }
                                else { root.navigate("purge:" + root.confirm-delete-id); }
                            } }
                    }
                }
                if root.listing && !root.in-trash: VerticalLayout {
                    height: 80px; spacing: 8px;
                    Label { text: "Search your notes"; }
                    EntryField { search: true; end-space: 64px; hint: "Type a title, word or date, like 25 Dec...";
                        property <int> seek: root.seek;
                        init => { if root.seek > 0 { self.focus(); } }
                        changed seek => { if root.seek > 0 { self.focus(); } }
                        text <=> root.query; enabled: !root.busy || root.searching;
                        edited(t) => { root.navigate("search:" + t); }
                        Action { x: parent.width - self.width - 2px; y: 2px; width: 52px; icon-only: true;
                            label: "Find notes by date"; glyph: @image-url("../assets/icons/icon_calendar.svg");
                            enabled: !root.busy || root.searching; clicked => { root.pick-day(true); } }
                    }
                }
                if root.listing && root.notes.length == 0: Text { height: 32px; color: Theme.ink;
                    text: root.in-trash ? "Trash is empty." : "No notes match your search.";
                }
                if root.listing: list := Page {
                    content-width: self.visible-width;
                    VerticalLayout { spacing: 16px; alignment: start;
                        for note[i] in root.notes: tile := Rectangle {
                            border-width: 2px; border-color: open.has-hover || opener.has-focus ? Theme.primary : Theme.line; border-radius: 4px; height: 118px;
                            background: Theme.paper;
                            HorizontalLayout { padding: 16px; spacing: 16px;
                                Rectangle {
                                    horizontal-stretch: 1;
                                    VerticalLayout { spacing: 8px;
                                        HorizontalLayout { spacing: 8px;
                                            Label { text: note.heading == "" ? "Untitled note" : note.heading; overflow: elide; horizontal-stretch: 1; font-size: 20px; }
                                            Text { text: note.date; color: Theme.support; font-size: 14px; vertical-alignment: center; }
                                        }
                                        Text { text: note.excerpt; wrap: word-wrap; overflow: elide; height: 50px; color: Theme.support; }
                                    }
                                    opener := FocusScope {
                                        enabled: !root.busy && !root.in-trash;
                                        accessible-role: button;
                                        accessible-label: note.heading == "" ? "Untitled note" : note.heading;
                                        accessible-action-default => { root.navigate(note.id); }
                                        init => {
                                            if i == min(root.card, root.notes.length - 1) { root.card = -1; self.focus(); }
                                        }
                                        changed has-focus => { if self.has-focus { list.reveal(tile.absolute-position.y, tile.height); } }
                                        key-pressed(e) => {
                                            if e.text == Key.Return || e.text == " " { root.navigate(note.id); return accept; }
                                            if e.text == Key.Backspace && e.modifiers.control { root.card = i; root.navigate("move:" + note.id); return accept; }
                                            return reject;
                                        }
                                    }
                                    open := TouchArea { enabled: !root.busy && !root.in-trash; clicked => { root.navigate(note.id); } }
                                }
                                VerticalLayout { alignment: center; Action { label: root.in-trash ? "Restore Note" : "Move to Trash";
                                    glyph: root.in-trash ? @image-url("../assets/icons/icon_restore_note.svg") : @image-url("../assets/icons/icon_trash.svg");
                                    primary: root.in-trash; enabled: !root.busy;
                                    clicked => { root.navigate((root.in-trash ? "restore:" : "move:") + note.id); } } }
                                if root.in-trash: VerticalLayout { alignment: center; Action { label: "Delete forever";
                                    glyph: @image-url("../assets/icons/icon_trash.svg");
                                    danger: true; enabled: !root.busy;
                                    clicked => { root.confirm-empty = false; root.confirm-delete-id = note.id; } } }
                            }
                        }
                    }
                }
                if !root.listing && root.finding > 0: HorizontalLayout { spacing: 8px;
                    EntryField { search: true; hint: "Find in this note"; text <=> root.needle;
                        property <int> asked: root.finding;
                        init => { self.focus(); root.find(0); }
                        changed asked => { if self.asked > 0 { self.focus(); } }
                        edited => { root.find(0); }
                        key(e) => {
                            if e.text == Key.Return { root.find(e.modifiers.shift ? -1 : 1); return accept; }
                            if e.text == Key.Escape { root.end-find(); return accept; }
                            return reject;
                        }
                    }
                    Label { text: root.matches; min-width: 96px; }
                    Action { label: "Next"; glyph: @image-url("../assets/icons/icon_search.svg"); clicked => { root.find(1); } }
                    Action { label: "Close"; glyph: @image-url("../assets/icons/icon_back.svg"); clicked => { root.end-find(); } }
                }
                if !root.listing && root.linking: HorizontalLayout { spacing: 8px;
                    address := EntryField { hint: "Web address, like example.com";
                        init => { self.text = root.active.look.link; self.focus(); }
                        key(e) => {
                            if e.text == Key.Return { if root.tool("link", self.text) { root.linking = false; } return accept; }
                            if e.text == Key.Escape { root.linking = false; root.move-caret(max(0, root.sel-to)); return accept; }
                            return reject;
                        }
                    }
                    Action { label: "Save link"; glyph: @image-url("../assets/icons/icon_saved.svg"); primary: true; clicked => { if root.tool("link", address.text) { root.linking = false; } } }
                    if root.active.look.link != "": Action { label: "Remove link"; glyph: @image-url("../assets/icons/icon_trash.svg"); clicked => { root.tool("unlink", ""); root.linking = false; } }
                    Action { label: "Cancel"; glyph: @image-url("../assets/icons/icon_back.svg"); clicked => { root.linking = false; root.move-caret(max(0, root.sel-to)); } }
                }
                if !root.listing: page := Page {
                    content-width: self.visible-width;
                    Rectangle {
                        min-height: 560px; background: Theme.paper; border-radius: 4px; border-width: 2px; border-color: Theme.line;
                        VerticalLayout { padding: 32px; spacing: 16px; alignment: start;
                            Rectangle {
                                height: 36px;
                                if root.heading == "": Text { width: parent.width; horizontal-alignment: left; text: "Untitled note"; color: Theme.support; font-family: "Pixelify Sans"; font-weight: 600; font-size: 30px; }
                                TextInput { width: parent.width; height: parent.height; color: Theme.primary; text: root.heading; edited => { if root.valid-title(self.text) {root.heading=self.text;} else {self.text=root.heading;} } single-line: true; enabled: !root.busy;
                                    accepted => { root.move-caret(root.spans[0].start); }
                                    key-pressed(e) => {
                                        if e.text == Key.DownArrow { root.move-caret(root.spans[0].start); return accept; }
                                        return root.app-key(e);
                                    }
                                    property <string> source: root.heading;
                                    changed source => { if self.text != self.source { self.text = self.source; } }
                                    accessible-label: "Note title"; font-size: 30px; font-family: "Pixelify Sans"; font-weight: 600; }
                            }
                            HorizontalLayout { alignment: start; spacing: 16px;
                                Action { label: root.day-label; font-family: "JetBrains Mono"; glyph: @image-url("../assets/icons/icon_calendar.svg"); enabled: !root.busy;
                                    clicked => { root.pick-day(false); } }
                                Text { text: ">_ " + root.modified; color: Theme.support; font-size: 14px; vertical-alignment: center; }
                            }
                            Rectangle { height: 2px; background: Theme.line; }
                            for row[i] in root.rows: HorizontalLayout {
                                spacing: 16px;
                                if row.task: VerticalLayout { alignment: start; TaskBox { checked: row.done; label: row.content; enabled: !root.busy; toggled => { root.toggle(root.spans[i].marker); } } }
                                Rectangle {
                                    horizontal-stretch: 1; min-height: max(root.rows.length == 1 && !row.task && !row.heading ? 360px : 32px,field.open ? field.preferred-height : view.preferred-height);
                                    view := StyledText {
                                        visible: !field.open;
                                        text: field.open ? @markdown("") : root.shown(row.source, row.done);
                                        default-font-size: field.font-size; default-font-family: field.font-family;
                                        default-color: field.ink; link-color: Theme.success;
                                        width: parent.width; y: 0px;
                                        link-clicked(url) => { root.ctrl = false; Platform.open-url(url); }
                                    }
                                    field := TextInput {
                                        width: parent.width; height: parent.height; text: row.content; wrap: word-wrap; single-line: false; enabled: !root.busy && (self.has-focus || !root.ctrl || root.caret-row == i);
                                        vertical-alignment: top;
                                        property <color> ink: row.done ? Theme.support : row.heading ? Theme.success : Theme.ink;
                                        color: self.open ? self.ink : transparent;
                                        property <bool> found: root.found-row == i;
                                        property <bool> open: self.has-focus || self.found;
                                        property <int> found-at: self.found ? root.match : -1;
                                        changed found-at => {
                                            if self.found { self.set-selection-offsets(root.caret-anchor, root.caret); }
                                        }
                                        font-size: row.heading ? 20px : 17px;
                                        font-family: row.heading ? "Pixelify Sans" : "JetBrains Mono";
                                        font-weight: row.heading ? 600 : 400;
                                        accessible-label: row.heading ? "Heading" : row.task ? "Checklist item" : "Note body";
                                        // Typing breaks the text binding, so undo has to push its text back.
                                        property <string> source: row.content;
                                        changed source => { if self.text != self.source { self.text = self.source; } }
                                        // Runs before the field's own cut and undo keys.
                                        key-pressed(e) => {
                                            if root.app-key(e) == accept { return accept; }
                                            if root.busy || e.modifiers.alt { return reject; }
                                            if (e.modifiers.control || e.text == Key.Tab || e.text == Key.Backtab
                                                || (e.text == Key.Backspace && self.cursor-position-byte-offset == 0 && self.anchor-position-byte-offset == 0))
                                                && root.format(i, self.anchor-position-byte-offset, self.cursor-position-byte-offset, e.text, e.modifiers.shift) { return accept; }
                                            if e.modifiers.control || e.modifiers.shift { return reject; }
                                            if e.text == Key.UpArrow && i > 0 && self.line <= 0px {
                                                root.move-caret(root.spans[i - 1].end);
                                                return accept;
                                            }
                                            if e.text == Key.DownArrow && i + 1 < root.rows.length && self.line + 2 * self.font-size > self.preferred-height {
                                                root.move-caret(root.spans[i + 1].start);
                                                return accept;
                                            }
                                            return reject;
                                        }
                                        // Top of the line holding the caret.
                                        property <length> line;
                                        cursor-position-changed(p) => {
                                            self.line = p.y;
                                            if self.open { page.reveal(self.absolute-position.y + p.y, 2 * self.font-size); }
                                        }
                                        init => {
                                            if root.caret-row == i {
                                                self.focus();
                                                self.set-selection-offsets(root.caret-anchor, root.caret);
                                                root.caret-row = -1;
                                            }
                                        }
                                        edited => { root.edit(i,self.text,self.cursor-position-byte-offset); }
                                        function report() { if self.has-focus { root.moved(i, self.anchor-position-byte-offset, self.cursor-position-byte-offset); } }
                                        changed cursor-position-byte-offset => { self.report(); }
                                        changed anchor-position-byte-offset => { self.report(); }
                                        changed has-focus => { self.report(); if !self.has-focus { root.flush-soon(); } }
                                    }
                                }
                            }
                        }
                    }
                }
                if root.listing: Rectangle { height: 2px; background: Theme.line; }
                HorizontalLayout { spacing: 8px;
                    if root.listing: Action { label: "Back to Current Note"; glyph: @image-url("../assets/icons/icon_back.svg"); enabled: !root.busy; clicked => { root.navigate(root.note-id); } }
                    if !root.listing: Action { label: "Undo"; glyph: @image-url("../assets/icons/icon_undo.svg"); enabled: root.can-undo && !root.busy; clicked => { root.history-step(false); } }
                    if !root.listing: Action { label: "Redo"; glyph: @image-url("../assets/icons/icon_redo.svg"); enabled: root.can-redo && !root.busy; clicked => { root.history-step(true); } }
                    Rectangle { horizontal-stretch: 1; }
                    if root.status == "Saved on this device": Image { source: @image-url("../assets/icons/icon_saved.svg"); width: 20px; image-fit: contain; colorize: Theme.success; }
                    Label { text: root.listing && !root.in-trash && root.status == "Saved on this device" ?
                        (root.query != "" ? root.notes.length + (root.notes.length == 1 ? " matching note" : " matching notes") :
                        root.notes.length + (root.notes.length == 1 ? " note" : " notes") + " saved on this device") : root.status;
                        color: root.status == "Saved on this device" ? Theme.success : Theme.support; wrap: word-wrap; }
                    if !root.listing: Text { color: Theme.support; font-size: 14px; text: root.count + (root.count == 1 ? " word" : " words"); vertical-alignment: center; }
                }
            }
        }
        if root.update-shown: Rectangle {
            background: #000000a0;
            // Clicks and keys stay with the popup.
            TouchArea { scroll-event(e) => { accept } }
            gate := FocusScope {
                property <bool> second-picked;
                property <int> step: root.update-installing ? 2 : root.update-progress >= 0 ? 1 : 0;
                property <bool> busy: self.step > 0;
                function pick() {
                    if root.update-installing { self.focus(); }
                    else if self.busy || self.second-picked { second.focus(); }
                    else { first.focus(); }
                }
                function key(e: KeyEvent) -> EventResult {
                    if e.text == Key.Tab || e.text == Key.Backtab { self.second-picked = !self.second-picked; self.pick(); return accept; }
                    if e.text == Key.Escape {
                        if root.update-progress >= 0 { root.update-cancel(); } else if !self.busy { root.update-later(); }
                        return accept;
                    }
                    return reject;
                }
                init => { self.pick(); }
                changed step => { self.second-picked = false; self.pick(); }
                capture-key-pressed(e) => { self.key(e) }
                key-pressed(e) => { self.key(e); return accept; }
                Rectangle {
                    width: min(root.width - 48px, 440px); height: box.preferred-height;
                    background: Theme.paper; border-radius: 4px; border-width: 2px; border-color: Theme.line;
                    box := VerticalLayout { padding: 24px; spacing: 16px;
                        Label { text: "An update is ready"; color: Theme.primary; font-size: 24px; }
                        if root.update-problem != "": Text { text: root.update-problem; color: Theme.error; wrap: word-wrap; }
                        if !gate.busy: Text { text: "Notey " + root.update-version + ". Your notes stay where they are." + root.update-note; color: Theme.ink; wrap: word-wrap; }
                        if root.update-installing: Text { text: "Installing… Notey will open again by itself."; color: Theme.ink; wrap: word-wrap; }
                        if root.update-progress >= 0: Text { text: "Downloading… " + floor(root.update-progress * 100) + "%"; color: Theme.ink; }
                        if root.update-progress >= 0: Rectangle { height: 8px; background: Theme.strip; border-radius: 4px;
                            accessible-role: progress-indicator; accessible-value: floor(root.update-progress * 100) + "%";
                            Rectangle { x: 0px; width: parent.width * min(1, root.update-progress); background: Theme.primary; border-radius: 4px; } }
                        HorizontalLayout { alignment: end; spacing: 8px;
                            second := Action { label: root.update-progress >= 0 ? "Cancel" : "Not now"; enabled: !root.update-installing; glyph: @image-url("../assets/icons/icon_back.svg");
                                clicked => { if gate.busy { root.update-cancel(); } else { root.update-later(); } } }
                            first := Action { label: root.update-problem == "" ? "Update now" : "Try again"; primary: true; enabled: !gate.busy; glyph: @image-url("../assets/icons/icon_update.svg"); clicked => { root.update-now(); } }
                        }
                    }
                }
            }
        }
        }
    }
}

fn update(editor: &Editor) {
    let body = editor.get_body();
    // Slint lays out a whole field on every key, so long ones make typing lag.
    let blocks = notey_core::blocks(&body, 4000);
    let rows = editor.get_rows();
    let lines: Vec<_> = (blocks.iter().enumerate())
        .map(|(i, b)| {
            let text = &body[b.start as usize..b.end as usize];
            let old = rows.row_data(i).filter(|old| old.source == text);
            // The same text reads differently after a hidden marker.
            let same = |old: &Line| (old.task || old.heading) == (b.marker >= 0 || b.heading);
            let (content, words) = old.filter(same).map_or_else(
                || {
                    let shown = show(text, inner(&body, b.start));
                    let words = |text: &str| text.split_whitespace().count();
                    let signs = shown.signs.iter().map(|s| words(&shown.text[s.clone()]));
                    let count = words(&shown.text) - signs.sum::<usize>();
                    (shown.text.into(), count as i32)
                },
                |old| (old.content, old.words),
            );
            Line {
                content,
                source: text.into(),
                words,
                task: b.marker >= 0,
                done: b.done,
                heading: b.heading,
            }
        })
        .collect();
    let spans = blocks.iter().map(|b| Span {
        start: b.start,
        end: b.end,
        marker: b.marker,
    });
    editor.set_spans(ModelRc::new(VecModel::from_iter(spans)));
    editor.set_count(lines.iter().map(|l| l.words).sum());
    if rows.row_count() == lines.len() {
        for (i, line) in lines.into_iter().enumerate() {
            if rows.row_data(i).as_ref() != Some(&line) {
                rows.set_row_data(i, line);
            }
        }
    } else {
        editor.set_rows(ModelRc::new(VecModel::from(lines)));
    }
    let caret = editor.get_sel_from()..editor.get_sel_to();
    if caret.start >= 0 && body.get(caret.start as usize..caret.end as usize).is_none() {
        editor.set_sel_from(-1);
    }
    editor.set_rendered_source(body);
    // With a caret, whatever placed it does this.
    if editor.get_sel_from() < 0 {
        show_active(editor);
    }
}

/// Whether a row starts after its own hidden marker.
fn inner(body: &str, start: i32) -> bool {
    start > 0 && !body[..start as usize].ends_with('\n')
}

/// A row's place in the body and its text without symbols.
fn row_text(ui: &Editor, row: usize) -> Option<(Span, Shown)> {
    let body = ui.get_body();
    let span = ui.get_spans().row_data(row)?;
    // Row offsets only fit the text they were built from.
    if body != ui.get_rendered_source() {
        return None;
    }
    let text = &body[span.start as usize..span.end as usize];
    let shown = show(text, inner(&body, span.start));
    Some((span, shown))
}

fn selection(ui: &Editor) -> Option<Range<usize>> {
    let from = usize::try_from(ui.get_sel_from()).ok()?;
    Some(from..ui.get_sel_to() as usize)
}

fn typing(ui: &Editor) -> Option<Styles> {
    let look = ui.get_typing();
    look.set.then(|| Styles {
        bold: look.bold,
        italic: look.italic,
        strike: look.strike,
        code: look.code,
        link: (!look.link.is_empty()).then(|| look.link.into()),
    })
}

/// Remembers the selection and how text typed there looks, and lights up the buttons.
fn select(ui: &Editor, from: i32, to: i32, typing: Option<Styles>) {
    ui.set_sel_from(from);
    ui.set_sel_to(to);
    ui.set_typing(typing.map(look).unwrap_or_default());
    show_active(ui);
}

fn look(styles: Styles) -> Look {
    Look {
        set: true,
        bold: styles.bold,
        italic: styles.italic,
        strike: styles.strike,
        code: styles.code,
        link: styles.link.unwrap_or_default().into(),
    }
}

fn show_active(ui: &Editor) {
    use notey_core::edit::BlockKind::*;
    let active = active(&ui.get_body(), selection(ui), typing(ui).as_ref());
    let line = match active.kind {
        Heading(_) => "heading",
        BulletList => "bullets",
        NumberedList => "numbers",
        Checklist => "checklist",
        Quote => "quote",
        Paragraph | CodeBlock => "",
    };
    ui.set_active(Active {
        line: line.into(),
        look: look(active.styles),
        move_in: active.can_move_in,
        move_out: active.can_move_out,
    });
}

/// Presses a formatting button. Returns false when it does not apply here.
fn tool(ui: &Editor, name: &str, url: &str) -> bool {
    let button = match name {
        "heading" => Button::Heading,
        "bullets" => Button::Bullets,
        "numbers" => Button::Numbers,
        "checklist" => Button::Checklist,
        "quote" => Button::Quote,
        "bold" => Button::Bold,
        "italic" => Button::Italic,
        "strike" => Button::Strike,
        "code" => Button::Code,
        "link" => Button::Link(url.into()),
        "unlink" => Button::Unlink,
        "divider" => Button::Divider,
        "in" => Button::MoveIn,
        _ => Button::MoveOut,
    };
    match press(&ui.get_body(), selection(ui), typing(ui).as_ref(), button) {
        Ok(edited) => {
            show_edit(ui, edited);
            true
        }
        Err(_) if name == "link" => {
            ui.set_edit_warning("Use a web address like example.com".into());
            false
        }
        Err(e) => {
            ui.set_edit_warning(e.into());
            false
        }
    }
}

/// Shows an edit in new fields, with the caret where it belongs.
fn show_edit(ui: &Editor, edited: Edited) {
    let (from, to) = (edited.start as i32, edited.end as i32);
    let taken = edited.text.chars().count() <= 2_000_000;
    apply_edit(ui, edited.text);
    if taken {
        place_caret(ui, from, to);
        select(ui, from, to, edited.typing);
    }
}

fn apply_edit(ui: &Editor, source: String) {
    let size = source.chars().count();
    if size > 2_000_000 {
        ui.set_edit_warning("Two million character limit reached".into());
        ui.set_rows(Default::default());
    } else {
        ui.set_edit_warning(
            if size > 200_000 {
                "Large note · Editing may slow down"
            } else {
                ""
            }
            .into(),
        );
        ui.set_body(source.into());
    }
    update(ui);
}

/// Rebuilds the rows so the one holding this byte range of the body takes the caret.
fn place_caret(ui: &Editor, from: i32, to: i32) {
    // A caret inside a hidden marker lands at the start of its text.
    let row = ui.get_spans().iter().position(|s| to <= s.end);
    if let Some((i, (span, shown))) = row.and_then(|i| Some((i, row_text(ui, i)?))) {
        let visible = |at: i32| shown.visible((at - span.start).max(0) as usize) as i32;
        ui.set_caret_anchor(visible(from));
        ui.set_caret(visible(to));
        ui.set_caret_row(i as i32);
        select(ui, from.max(span.start), to.max(span.start), None);
    }
    // New rows create new fields, which take the caret as they appear.
    ui.set_rows(ModelRc::new(VecModel::from_iter(ui.get_rows().iter())));
}

/// Applies a SPEC-EDITOR shortcut or list key to a selection in one row. Returns false for any other key.
fn format(ui: &Editor, index: i32, from: i32, to: i32, key: &str, shift: bool) -> bool {
    use notey_core::edit::{BlockKind::*, set_block};
    let source = ui.get_body();
    let index = index as usize;
    let (Some(row), Some((span, _))) = (ui.get_rows().row_data(index), row_text(ui, index)) else {
        return false;
    };
    moved(ui, index as i32, from, to);
    let block = |kind| {
        let line = source[..ui.get_sel_to() as usize].matches('\n').count();
        match set_block(&source, line, kind) {
            Ok((text, caret)) => {
                apply_edit(ui, text);
                place_caret(ui, caret as i32, caret as i32);
            }
            Err(e) => ui.set_edit_warning(e.into()),
        }
    };
    let key_is = |k: slint::platform::Key| slint::SharedString::from(k) == key;
    if key_is(slint::platform::Key::Backspace) {
        if span.start == 0 || shift || from != to || to != 0 {
            return false;
        }
        if row.heading || row.task {
            block(Paragraph);
            let start = source[..span.start as usize]
                .rfind('\n')
                .map_or(0, |n| n as i32 + 1);
            place_caret(ui, start, start);
            return true;
        }
        // Joins the row above.
        let Some((above, shown)) = index.checked_sub(1).and_then(|i| row_text(ui, i)) else {
            return false;
        };
        let block = above.start as usize..span.end as usize;
        let mut text = show(&source[block.clone()], inner(&source, above.start)).text;
        let caret = shown.text.len();
        let gap = if text[caret..].starts_with('\r') {
            2
        } else {
            1
        };
        text.replace_range(caret..caret + gap, "");
        return match type_into(&source, block, &text, caret, None) {
            Ok(edited) => {
                show_edit(ui, edited);
                true
            }
            Err(_) => false,
        };
    }
    if key_is(slint::platform::Key::Tab) || key_is(slint::platform::Key::Backtab) {
        let active = ui.get_active();
        if !["bullets", "numbers", "checklist"].contains(&active.line.as_str()) {
            return false;
        }
        let out = key_is(slint::platform::Key::Backtab);
        if if out { active.move_out } else { active.move_in } {
            tool(ui, if out { "out" } else { "in" }, "");
        }
        return true;
    }
    // shortcut: shifted keys match a US layout, use physical keys if other layouts are reported.
    let name = match (key, shift) {
        ("b", false) => "bold",
        ("i", false) => "italic",
        ("X" | "x", true) => "strike",
        ("e", false) => "code",
        (">" | ".", true) => "quote",
        ("&" | "7", true) => "numbers",
        ("*" | "8", true) => "bullets",
        ("(" | "9", true) => "checklist",
        ("l", false) => {
            ui.set_linking(true);
            return true;
        }
        ("E" | "e", true) => {
            block(CodeBlock);
            return true;
        }
        ("1", false) => {
            block(Heading(1));
            return true;
        }
        ("2", false) => {
            block(Heading(2));
            return true;
        }
        ("3", false) => {
            block(Heading(3));
            return true;
        }
        ("0", false) => {
            block(Paragraph);
            return true;
        }
        _ => return false,
    };
    tool(ui, name, "");
    true
}

/// A field reports its caret. Fields repeat the one they were given, which must not end a pressed style.
fn moved(ui: &Editor, row: i32, anchor: i32, caret: i32) {
    let Some((span, shown)) = row_text(ui, row as usize) else {
        return;
    };
    let (from, to) = (anchor.min(caret) as usize, anchor.max(caret) as usize);
    let known = |at: i32, shows: usize| {
        (span.start..=span.end).contains(&at) && shown.visible((at - span.start) as usize) == shows
    };
    if !known(ui.get_sel_from(), from) || !known(ui.get_sel_to(), to) {
        let source = |at| span.start + shown.source(at) as i32;
        select(ui, source(from), source(to), None);
    }
}

/// Row and byte range of every match, ignoring case.
fn find_all(rows: &[Line], needle: &str) -> Vec<(i32, i32, i32)> {
    let needle: String = needle.to_lowercase();
    let mut found = vec![];
    for (row, line) in rows.iter().enumerate() {
        let mut next = 0;
        for (start, _) in line.content.char_indices() {
            if needle.is_empty() || start < next {
                continue;
            }
            let mut rest = needle.as_str();
            for (at, c) in line.content[start..].char_indices() {
                let lower: String = c.to_lowercase().collect();
                let Some(left) = rest.strip_prefix(lower.as_str()) else {
                    break;
                };
                rest = left;
                if rest.is_empty() {
                    next = start + at + c.len_utf8();
                    found.push((row as i32, start as i32, next as i32));
                    break;
                }
            }
        }
    }
    found
}

fn editor() -> Result<Editor, slint::PlatformError> {
    let ui = Editor::new()?;
    ui.on_today(|| storage::calendar_day(&notey_core::vault::today().to_string()));
    let weak = ui.as_weak();
    ui.on_valid_title(move |text| {
        let valid = text.chars().count() <= 200 && !text.contains(['\n', '\r']);
        if let Some(ui) = weak.upgrade() {
            ui.set_edit_warning(
                if valid {
                    ""
                } else {
                    "Use one line of up to 200 characters"
                }
                .into(),
            );
        }
        valid
    });
    let weak = ui.as_weak();
    ui.on_refresh(move || {
        if let Some(ui) = weak.upgrade()
            && ui.get_rendered_source() != ui.get_body()
        {
            update(&ui);
        }
    });
    let weak = ui.as_weak();
    ui.on_edit(move |index, text, caret| {
        if let Some(ui) = weak.upgrade()
            && ui.get_body() == ui.get_rendered_source()
            && let Some(span) = ui.get_spans().row_data(index as usize)
        {
            let block = span.start as usize..span.end as usize;
            let caret = caret as usize;
            let look = typing(&ui);
            let Ok(edited) = type_into(&ui.get_body(), block, &text, caret, look.as_ref()) else {
                // The field goes back to what the note says.
                place_caret(&ui, span.start, span.start);
                return;
            };
            let count = ui.get_rows().row_count();
            let at = edited.start as i32;
            let (source, look) = (edited.text, edited.typing);
            apply_edit(&ui, source);
            let row = row_text(&ui, index as usize);
            // Another block now holds the caret, the text shows differently, or every field was rebuilt.
            let kept = row.is_some_and(|(new, shown)| {
                new.start == span.start
                    && at <= new.end
                    && shown.text == text.as_str()
                    && shown.visible((at - new.start) as usize) == caret
            });
            if !kept || ui.get_rows().row_count() != count {
                place_caret(&ui, at, at);
            }
            select(&ui, at, at, look);
        }
    });
    let weak = ui.as_weak();
    ui.on_moved(move |row, anchor, caret| {
        if let Some(ui) = weak.upgrade() {
            moved(&ui, row, anchor, caret);
        }
    });
    let weak = ui.as_weak();
    ui.on_tool(move |name, url| weak.upgrade().is_some_and(|ui| tool(&ui, &name, &url)));
    ui.on_shown(|text, done| {
        notey_core::display_markdown(&text, done)
            .and_then(|m| slint::StyledText::from_markdown(&m).ok())
            .unwrap_or_else(|| slint::StyledText::from_plain_text(&text))
    });
    let weak = ui.as_weak();
    ui.on_find(move |step| {
        let Some(ui) = weak.upgrade() else { return };
        let rows: Vec<_> = ui.get_rows().iter().collect();
        let found = find_all(&rows, &ui.get_needle());
        ui.set_found_row(-1);
        if found.is_empty() {
            let none = !ui.get_needle().is_empty();
            ui.set_matches(if none { "No matches" } else { "" }.into());
            return;
        }
        let at = if step == 0 { 0 } else { ui.get_match() + step };
        let at = at.rem_euclid(found.len() as i32);
        let (row, start, end) = found[at as usize];
        ui.set_match(at);
        ui.set_matches(format!("{} of {}", at + 1, found.len()).into());
        ui.set_caret_anchor(start);
        ui.set_caret(end);
        ui.set_found_row(row);
        // The field has no focus, so it reports no selection for the buttons.
        moved(&ui, row, start, end);
    });
    let weak = ui.as_weak();
    ui.on_end_find(move || {
        let Some(ui) = weak.upgrade() else { return };
        ui.set_finding(0);
        let row = ui.get_found_row();
        ui.set_found_row(-1);
        // Leaves the match selected and ready to edit.
        let (from, to) = (ui.get_caret_anchor() as usize, ui.get_caret() as usize);
        match usize::try_from(row).ok().and_then(|row| row_text(&ui, row)) {
            Some((span, shown)) => {
                let source = |at| span.start + shown.source(at) as i32;
                place_caret(&ui, source(from), source(to));
            }
            None => place_caret(&ui, 0, 0),
        }
    });
    let weak = ui.as_weak();
    ui.on_move_caret(move |to| {
        if let Some(ui) = weak.upgrade() {
            place_caret(&ui, to, to);
        }
    });
    let weak = ui.as_weak();
    ui.on_format(move |index, anchor, caret, key, shift| {
        weak.upgrade().is_some_and(|ui| {
            format(
                &ui,
                index,
                anchor.min(caret),
                anchor.max(caret),
                &key,
                shift,
            )
        })
    });
    let weak = ui.as_weak();
    ui.on_toggle(move |position| {
        if let Some(ui) = weak.upgrade() {
            if ui.get_body() == ui.get_rendered_source()
                && let Some(body) = notey_core::toggle(&ui.get_body(), position as usize)
            {
                ui.set_body(body.into());
            }
            update(&ui);
        }
    });
    Ok(ui)
}

// Appearance belongs to the desktop user, independent of the notes and their backups.
fn configure_theme(ui: &Editor, directory: std::path::PathBuf) {
    let path = directory.join("appearance");
    match std::fs::read_to_string(&path) {
        Ok(value) => ui.set_dark(value.trim() == "dark"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => ui.set_theme_error("Could not read the appearance setting.".into()),
    }
    let weak = ui.as_weak();
    ui.on_toggle_theme(move || {
        let Some(ui) = weak.upgrade() else { return };
        let dark = !ui.get_dark();
        ui.set_dark(dark);
        let result = std::fs::create_dir_all(&directory)
            .and_then(|_| std::fs::write(&path, if dark { "dark" } else { "light" }));
        ui.set_theme_error(
            if result.is_ok() {
                ""
            } else {
                "Theme changed for this session only. Could not save the setting."
            }
            .into(),
        );
    });
}

// Position is left to the system: a saved one could be on a monitor that is gone.
fn configure_window(ui: &Editor, directory: std::path::PathBuf) {
    let path = directory.join("window");
    let read = |path: &std::path::Path| -> Option<(f32, f32, bool)> {
        let text = std::fs::read_to_string(path).ok()?;
        let mut parts = text.split_whitespace();
        let mut side = || {
            parts
                .next()?
                .parse()
                .ok()
                .filter(|v| (480. ..=10000.).contains(v))
        };
        Some((side()?, side()?, parts.next()? == "maximized"))
    };
    if let Some((width, height, maximized)) = read(&path) {
        ui.window().set_size(slint::LogicalSize::new(width, height));
        // shortcut: the first state report undoes this if set sooner, use a window event if Slint adds one.
        let weak = ui.as_weak();
        slint::Timer::single_shot(std::time::Duration::from_millis(200), move || {
            if let Some(ui) = weak.upgrade() {
                ui.window().set_maximized(maximized);
            }
        });
    }
    let weak = ui.as_weak();
    ui.on_closing(move || {
        let Some(ui) = weak.upgrade() else { return };
        let window = ui.window();
        let size = window.size().to_logical(window.scale_factor());
        let maximized = window.is_maximized();
        // Keep the size to return to when leaving maximized.
        let (width, height) = match read(&path) {
            Some((w, h, _)) if maximized => (w, h),
            _ => (size.width, size.height),
        };
        let state = if maximized { "maximized" } else { "normal" };
        // Losing the window size is not worth interrupting a close.
        let _ = std::fs::create_dir_all(&directory)
            .and_then(|_| std::fs::write(&path, format!("{width} {height} {state}")));
    });
}

fn startup_message(error: &(dyn std::error::Error + 'static)) -> String {
    match error.downcast_ref::<std::io::Error>() {
        Some(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
            "Notey is already open. Look for its other window.".into()
        }
        _ => format!("{error}\n\nYour notes have not been changed."),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Err(error) = run() else { return Ok(()) };
    let window = StartupError::new()?;
    window.set_message(startup_message(error.as_ref()).into());
    let weak = window.as_weak();
    window.on_close(move || {
        let _ = weak.upgrade().map(|w| w.hide());
    });
    window.run()?;
    Err(error)
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let ui = editor()?;
    let config = std::env::var_os(if cfg!(windows) {
        "APPDATA"
    } else {
        "XDG_CONFIG_HOME"
    })
    .filter(|v| !v.is_empty())
    .map(std::path::PathBuf::from)
    .or_else(|| std::env::var_os("HOME").map(|v| std::path::PathBuf::from(v).join(".config")))
    .ok_or("Cannot locate desktop settings directory")?;
    configure_theme(&ui, config.join("notey"));
    configure_window(&ui, config.join("notey"));
    if std::env::args().any(|arg| arg == "--large") {
        ui.set_body(
            "A line of sample text for the editor.  \n"
                .repeat(500)
                .into(),
        );
    } else {
        storage::attach(&ui, open_vault(&storage::default_path()?)?);
    }
    let restart = update::attach(&ui, config.join("notey").join("update-later"));
    update(&ui);
    ui.run()?;
    if let Some(program) = restart() {
        std::process::Command::new(program)
            .arg(update::RESTARTED)
            .spawn()?;
    }
    Ok(())
}

fn open_vault(path: &std::path::Path) -> std::io::Result<notey_core::vault::Draft> {
    let mut tries = if std::env::args().any(|arg| arg == update::RESTARTED) {
        50
    } else {
        0
    };
    loop {
        match notey_core::vault::Draft::open_editor(path, std::env::consts::OS) {
            // The version before this one is still closing.
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && tries > 0 => tries -= 1,
            result => return result,
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

#[test]
fn a_second_launch_explains_itself() {
    let temp = tempfile::tempdir().unwrap();
    let _first = notey_core::vault::Draft::open(temp.path(), "test").unwrap();
    let error = notey_core::vault::Draft::open_editor(temp.path(), "test")
        .err()
        .unwrap();
    assert!(startup_message(&error).contains("already open"));
}

#[test]
fn editor_smoke() {
    use slint::Model;
    i_slint_backend_testing::init_no_event_loop();
    let ui = editor().unwrap();
    ui.window().set_size(slint::LogicalSize::new(899., 700.));
    ui.invoke_tool("heading".into(), "".into());
    assert!(ui.get_rows().row_data(0).unwrap().heading);
    ui.window().set_size(slint::LogicalSize::new(900., 700.));
    ui.invoke_edit(0, "Title".into(), 5);
    assert_eq!(ui.get_body().as_str(), "# Title");
    ui.set_sel_from(-1);
    ui.invoke_tool("checklist".into(), "".into());
    assert_eq!(ui.get_spans().row_data(1).unwrap().marker, 10);
    ui.invoke_edit(1, "Buy tea".into(), 7);
    assert_eq!(ui.get_body().as_str(), "# Title\n- [ ] Buy tea");
    assert!(!ui.invoke_valid_title("a".repeat(201).into()));
    let before = ui.get_body();
    apply_edit(&ui, "a".repeat(2_000_001));
    assert_eq!(ui.get_body(), before);
    let body = "a".repeat(19992) + "\n- [ ] x";
    ui.set_body(body.into());
    update(&ui);
    assert_eq!(ui.get_count(), 2);
    assert_eq!(ui.get_rows().row_count(), 2);
    ui.invoke_toggle(19995);
    assert!(ui.get_body().ends_with("- [x] x"));
    ui.set_body("- [ ] new".into());
    ui.invoke_toggle(2);
    assert_eq!(ui.get_body().as_str(), "- [ ] new");
}

#[test]
fn desktop_autosave_and_immediate_close() {
    use i_slint_backend_testing::mock_elapsed_time;
    use std::{fs, time::Duration};
    i_slint_backend_testing::init_no_event_loop();
    let temp = tempfile::tempdir().unwrap();
    let draft = notey_core::vault::Draft::open(temp.path(), "test").unwrap();
    let path = fs::read_dir(temp.path().join("notes"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let ui = editor().unwrap();
    storage::attach(&ui, draft);
    ui.show().unwrap();
    let wait_saved = || {
        for _ in 0..2000 {
            slint::platform::update_timers_and_animations();
            if ui.get_status().contains("Saved") {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
            mock_elapsed_time(Duration::from_millis(65));
        }
        panic!("save timed out · {}", ui.get_status());
    };
    ui.set_body("first".into());
    mock_elapsed_time(Duration::from_millis(1));
    slint::platform::update_timers_and_animations();
    assert!(ui.get_status().contains("Saving"), "{}", ui.get_status());
    mock_elapsed_time(Duration::from_millis(351));
    wait_saved();
    assert_eq!(fs::read_to_string(&path).unwrap(), "first");
    ui.set_body("last edit 📝".into());
    ui.window()
        .dispatch_event(slint::platform::WindowEvent::CloseRequested);
    assert_eq!(fs::read_to_string(&path).unwrap(), "last edit 📝");
    ui.show().unwrap();
    let meta = temp.path().join(format!("meta/{}.json", ui.get_note_id()));
    let good = fs::read(&meta).unwrap();
    fs::write(&meta, "{").unwrap();
    ui.set_body("unfinished".into());
    ui.invoke_queue_save();
    ui.window()
        .dispatch_event(slint::platform::WindowEvent::CloseRequested);
    assert!(ui.get_status().contains("Save error"));
    assert!(ui.window().is_visible());
    assert_eq!(fs::read_to_string(&path).unwrap(), "last edit 📝");
    fs::write(&meta, good).unwrap();
    mock_elapsed_time(Duration::from_secs(1));
    wait_saved();
    assert_eq!(fs::read_to_string(&path).unwrap(), "unfinished");
    // Another program's version is kept, and the window still closes.
    fs::write(&path, "external edit").unwrap();
    ui.set_body("mine".into());
    ui.invoke_queue_save();
    mock_elapsed_time(Duration::from_millis(351));
    wait_saved();
    for _ in 0..2000 {
        if !ui.get_notice().is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
        mock_elapsed_time(Duration::from_millis(65));
        slint::platform::update_timers_and_animations();
    }
    assert!(ui.get_notice().contains("changed outside"));
    ui.window()
        .dispatch_event(slint::platform::WindowEvent::CloseRequested);
    assert!(!ui.window().is_visible());
    assert_eq!(fs::read_to_string(path).unwrap(), "mine");
    ui.hide().unwrap();
}

#[test]
fn switch_before_debounce_and_recover_failed_switch() {
    use slint::Model;
    use std::time::Duration;
    i_slint_backend_testing::init_no_event_loop();
    let temp = tempfile::tempdir().unwrap();
    let draft = notey_core::vault::Draft::open(temp.path(), "test").unwrap();
    let ui = editor().unwrap();
    storage::attach(&ui, draft);
    ui.show().unwrap();
    let wait_navigation = || {
        for _ in 0..2000 {
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(65));
            slint::platform::update_timers_and_animations();
            if !ui.get_busy() {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("switch timed out");
    };
    let go = |target| {
        ui.invoke_navigate(target);
        wait_navigation();
    };
    let first = ui.get_note_id();
    ui.set_heading("First".into());
    ui.set_body("earlier".into());
    ui.invoke_queue_save();
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(351));
    slint::platform::update_timers_and_animations();
    // Queue navigation before the next poll can apply the earlier save reply.
    ui.set_body("one".into());
    ui.invoke_navigate("".into());
    ui.window()
        .dispatch_event(slint::platform::WindowEvent::CloseRequested);
    assert!(ui.window().is_visible());
    assert!(ui.get_busy());
    wait_navigation();
    assert_ne!(ui.get_note_id(), first);
    assert!(ui.get_body().is_empty());
    ui.set_heading("Second".into());
    ui.set_body("two".into());
    ui.invoke_history_step(false);
    assert_eq!(ui.get_body(), "");
    ui.invoke_history_step(true);
    assert_eq!(ui.get_body(), "two");
    go("list".into());
    assert_eq!(ui.get_notes().row_count(), 2);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let folder = temp.path().join("meta");
        let permissions = folder.metadata().unwrap().permissions();
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o500)).unwrap();
        // Root can bypass permissions. Only exercise this path when writes really fail.
        if tempfile::NamedTempFile::new_in(&folder).is_err() {
            let second = ui.get_note_id();
            go(format!("move:{second}").into());
            assert!(
                ui.get_status().contains("Operation failed"),
                "{}",
                ui.get_status()
            );
            assert_eq!(ui.get_note_id(), first);
            assert_eq!(ui.get_body(), "one");
        }
        std::fs::set_permissions(&folder, permissions).unwrap();
        go("list".into());
    }
    go("search:one".into());
    assert_eq!(ui.get_notes().row_count(), 1);
    // Changing the date saves the open text first and makes the note findable by day.
    go(first.clone());
    ui.set_body("one more".into());
    go("date:2024-02-29".into());
    assert_eq!(ui.get_day_label(), "Thu, 29 Feb 2024");
    assert_eq!(ui.get_day_date().day, 29);
    assert_eq!(ui.get_body(), "one more");
    go("search:29 Feb".into());
    assert_eq!(ui.get_notes().row_data(0).unwrap().id, first);
    assert!(
        ui.get_notes()
            .row_data(0)
            .unwrap()
            .date
            .starts_with("Thu, 29 Feb 2024")
    );
    go(first.clone());
    ui.set_body("one".into());
    go("search:missing".into());
    assert_eq!(ui.get_notes().row_count(), 0);
    go("list".into());
    go(format!("move:{first}").into());
    assert_eq!(ui.get_notes().row_count(), 1);
    go("trash".into());
    assert_eq!(ui.get_notes().row_data(0).unwrap().id, first);
    go(format!("restore:{first}").into());
    assert_eq!(ui.get_notes().row_count(), 0);
    let backup = temp.path().join("backup.zip");
    go(format!("zip:{}", backup.display()).into());
    assert!(std::fs::metadata(backup).unwrap().len() > 0);
    go(first.clone());
    assert!(!ui.get_can_undo());
    assert_eq!(ui.get_heading(), "First");
    assert_eq!(ui.get_body(), "one");
    let path = temp.path().join(format!("notes/{first}.md"));
    let meta = temp.path().join(format!("meta/{first}.json"));
    let good = std::fs::read(&meta).unwrap();
    std::fs::write(&meta, "{").unwrap();
    ui.set_body("unsaved".into());
    go("".into());
    assert_eq!(ui.get_note_id(), first);
    assert_eq!(ui.get_body(), "unsaved");
    assert!(ui.get_status().contains("Save error"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "one");
    std::fs::write(&meta, good).unwrap();
    std::fs::write(&path, "external").unwrap();
    go("".into());
    assert_ne!(ui.get_note_id(), first);
    assert_eq!(std::fs::read_to_string(path).unwrap(), "unsaved");
    go("search:external".into());
    assert_eq!(ui.get_notes().row_count(), 1);
    ui.hide().unwrap();
}

#[test]
fn window_size_survives_and_bad_values_are_ignored() {
    i_slint_backend_testing::init_no_event_loop();
    let settings = tempfile::tempdir().unwrap();
    let open = || {
        let ui = editor().unwrap();
        ui.window().set_size(slint::LogicalSize::new(1060., 700.));
        configure_window(&ui, settings.path().into());
        ui
    };
    let ui = open();
    ui.window().set_size(slint::LogicalSize::new(900., 650.));
    ui.invoke_closing();
    assert_eq!(open().window().size().width, 900);
    std::fs::write(settings.path().join("window"), "NaN 9e9 normal").unwrap();
    assert_eq!(open().window().size().width, 1060);
}

#[test]
fn theme_survives_reopening_and_leaves_source_intact() {
    i_slint_backend_testing::init_no_event_loop();
    let settings = tempfile::tempdir().unwrap();
    for expected in [true, false, true] {
        let ui = editor().unwrap();
        configure_theme(&ui, settings.path().into());
        assert_eq!(ui.get_dark(), expected);
        ui.set_body("# Notes\n- [x] Tea".into());
        ui.invoke_toggle_theme();
        assert_eq!(ui.get_dark(), !expected);
        assert_eq!(ui.get_body(), "# Notes\n- [x] Tea");
        assert!(ui.get_theme_error().is_empty());
    }
}

#[test]
fn buttons_and_hidden_symbols() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = editor().unwrap();
    let set = |text: &str| {
        ui.set_body(text.into());
        update(&ui);
    };
    let tool = |name: &str| ui.invoke_tool(name.into(), "".into());
    let body = || ui.get_body().to_string();
    let row = |i| ui.get_rows().row_data(i).unwrap();
    set("- a **b**");
    assert_eq!(row(0).content, "• a b");
    assert_eq!(ui.get_count(), 2);
    ui.invoke_edit(0, "• a bc".into(), 8);
    assert_eq!(body(), "- a **bc**");
    assert!(ui.get_active().look.bold && ui.get_active().line == "bullets");
    assert_eq!(find_all(&[row(0)], "a bc"), [(0, 4, 8)]);

    assert!(tool("heading"));
    assert_eq!(body(), "# a **bc**");
    assert!(row(0).heading && row(0).content == "a bc");
    // The caret stayed after the bold word, so pressing Bold ends it.
    assert_eq!((ui.get_caret_row(), ui.get_caret()), (0, 4));
    assert!(tool("bold"));
    // The new field reports the caret it was given. That is not a move.
    ui.invoke_moved(0, 4, 4);
    ui.invoke_edit(0, "a bcd".into(), 5);
    assert_eq!(body(), "# a **bc**d");
    ui.invoke_moved(0, 0, 1);
    assert!(tool("italic"));
    assert_eq!(body(), "# *a* **bc**d");
    assert_eq!((ui.get_caret_anchor(), ui.get_caret()), (0, 1));

    // Offsets sit after emoji and earlier rows.
    set("📝 x\n- [ ] **é** a");
    ui.invoke_moved(1, 3, 4);
    assert!(tool("bold"));
    assert_eq!(body(), "📝 x\n- [ ] **é a**");
    assert!(!ui.invoke_tool("link".into(), "not an address".into()));
    assert!(ui.get_edit_warning().contains("example.com"));
    assert!(ui.invoke_tool("link".into(), "a.b".into()));
    assert!(body().contains("](https://a.b)"), "{}", body());
    assert_eq!(ui.get_active().look.link, "https://a.b");
    assert!(ui.invoke_tool("unlink".into(), "".into()));
    assert_eq!(body(), "📝 x\n- [ ] **é a**");

    // Looking around changes nothing, whatever the note holds.
    let odd =
        "__a__ *b*\r\n* c\n+ d\n3) e\n```\n**f**\n```\n![g](h.png) <b>\n***\n- [X] i\n### j ##\n";
    set(odd);
    for i in 0..ui.get_rows().row_count() as i32 {
        ui.invoke_moved(i, 0, 1);
        ui.invoke_move_caret(ui.get_sel_to());
    }
    assert_eq!(body(), odd);

    // A highlighted match is what the buttons change.
    set("keep this\n# find *me*");
    ui.invoke_moved(0, 0, 9);
    ui.set_needle("me".into());
    ui.invoke_find(0);
    assert!(ui.get_active().line == "heading" && ui.get_active().look.italic);
    assert!(tool("bold"));
    assert_eq!(body(), "keep this\n# find ***me***");

    // Backspace joins a code block to the item above, with the caret between them.
    set("- a📝\n```\ncode\n```");
    ui.invoke_edit(0, "• a📝```\ncode\n```".into(), 9);
    assert_eq!(ui.get_sel_from(), 7);
    assert!(ui.invoke_format(0, 9, 9, "1".into(), false));
    assert!(body().starts_with("# a📝"), "{}", body());

    // Without a caret, buttons work at the end.
    set("a");
    ui.set_sel_from(-1);
    assert!(tool("numbers"));
    assert_eq!(body(), "a\n1. ");
    // Opening another note forgets the caret of the last one.
    set("long enough");
    ui.invoke_moved(0, 9, 9);
    set("b");
    assert!(tool("divider"));
    assert_eq!(body(), "b\n\n---\n");
}

#[test]
fn shortcuts_format_the_selection_and_keep_the_caret() {
    use slint::platform::{Key, WindowEvent};
    i_slint_backend_testing::init_no_event_loop();
    let temp = tempfile::tempdir().unwrap();
    let draft = notey_core::vault::Draft::open(temp.path(), "test").unwrap();
    let ui = editor().unwrap();
    storage::attach(&ui, draft);
    ui.show().unwrap();
    let tick = || {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(65));
        slint::platform::update_timers_and_animations();
    };
    let press = |modifiers: &[Key], text: &str| {
        let keys = modifiers.iter().map(|k| slint::SharedString::from(*k));
        let keys: Vec<_> = keys.chain([text.into()]).collect();
        for text in keys.iter().cloned() {
            ui.window().dispatch_event(WindowEvent::KeyPressed { text });
        }
        for text in keys.into_iter().rev() {
            ui.window()
                .dispatch_event(WindowEvent::KeyReleased { text });
        }
        tick();
    };
    let ctrl = [Key::Control];
    let both = [Key::Control, Key::Shift];
    let body = || ui.get_body().to_string();
    let body_field = || {
        ui.set_caret_anchor(0);
        ui.set_caret(0);
        ui.set_caret_row(0);
        ui.set_rows(ModelRc::new(VecModel::from_iter(ui.get_rows().iter())));
        tick();
    };

    tick();
    body_field();
    press(&ctrl, "1");
    assert_eq!(body(), "# ");
    press(&[], "é");
    assert_eq!(body(), "# é");
    press(&ctrl, "0");
    assert_eq!(body(), "é");
    press(&ctrl, "a");
    press(&ctrl, "b");
    assert_eq!(body(), "**é**");
    press(&ctrl, "b");
    assert_eq!(body(), "é");
    press(&both, "X");
    assert_eq!(body(), "~~é~~");
    press(&ctrl, "z");
    assert_eq!(body(), "é");
    press(&ctrl, "y");
    assert_eq!(body(), "~~é~~");

    ui.set_body("site".into());
    tick();
    body_field();
    press(&[], "a");
    assert_eq!(body(), "asite");
    press(&ctrl, "z");
    assert_eq!(body(), "site");
    press(&[], "b");
    assert!(!body().contains('a'), "{}", body());
    press(&ctrl, "z");
    press(&ctrl, "a");
    press(&ctrl, "l");
    for c in ["x", ".", "y"] {
        press(&[], c);
    }
    press(&[], &slint::SharedString::from(Key::Return));
    assert_eq!(body(), "[site](https://x.y)");
    press(&both, "(");
    assert_eq!(body(), "- [ ] [site](https://x.y)");

    ui.set_body("```\ncode\n```".into());
    tick();
    body_field();
    press(&ctrl, "b");
    assert_eq!(body(), "```\ncode\n```");
    assert!(ui.get_edit_warning().contains("code block"));

    let key = |k: Key| slint::SharedString::from(k);
    let (enter, tab) = (key(Key::Return), key(Key::Tab));
    let start = |text: &str| {
        ui.set_body(text.into());
        tick();
        body_field();
    };
    start("");
    for c in ["-", " ", "a"] {
        press(&[], c);
    }
    press(&[], &enter);
    press(&[], "b");
    press(&[], &tab);
    press(&[], &tab);
    press(&[], "c");
    assert_eq!(body(), "- a\n  - bc");
    press(&[Key::Shift], &key(Key::Backtab));
    press(&[], &enter);
    press(&[], &enter);
    press(&[], "d");
    assert_eq!(body(), "- a\n- bc\nd");

    start("");
    for c in ["#", " ", "T"] {
        press(&[], c);
    }
    press(&[], &enter);
    press(&[], "x");
    assert_eq!(body(), "# T\nx");
    press(&[], &key(Key::UpArrow));
    press(&[], "1");
    press(&[], &key(Key::DownArrow));
    press(&[], "2");
    assert_eq!(body(), "# T1\n2x");
    press(&[], &key(Key::LeftArrow));
    press(&[], &key(Key::Backspace));
    press(&[], "3");
    assert_eq!(body(), "# T132x");
    press(&ctrl, "z");
    press(&ctrl, "z");
    press(&[], "4");
    assert_eq!(body(), "# T1\n42x");

    start("- [ ] a");
    press(&[], &key(Key::Backspace));
    press(&[], "z");
    assert_eq!(body(), "za");

    // A click on formatted text starts editing it. The test backend cannot find links.
    ui.window().set_size(slint::LogicalSize::new(900., 700.));
    ui.set_body("**site**\n# T".into());
    tick();
    press(&[], &key(Key::DownArrow));
    let position = slint::LogicalPosition::new(110., 334.);
    let button = slint::platform::PointerEventButton::Left;
    ui.window()
        .dispatch_event(WindowEvent::PointerPressed { position, button });
    ui.window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
    tick();
    press(&[], "q");
    assert!(
        body().ends_with("\n# T") && body().contains('q'),
        "{}",
        body()
    );

    start("Éa x\n# éA\n- [ ] éa");
    press(&ctrl, "f");
    for c in ["é", "a"] {
        press(&[], c);
    }
    assert_eq!(ui.get_matches(), "1 of 3");
    press(&[], &enter);
    assert_eq!(ui.get_matches(), "2 of 3");
    press(&[Key::Shift], &enter);
    press(&[Key::Shift], &enter);
    assert_eq!(ui.get_matches(), "3 of 3");
    assert_eq!(body(), "Éa x\n# éA\n- [ ] éa");
    press(&[], &key(Key::Escape));
    press(&[], "b");
    assert_eq!(body(), "Éa x\n# éA\n- [ ] b");

    // Typing at the end of a full block carries on in the next one.
    let long = "a line of text\n".repeat(270);
    start(&long);
    assert_eq!(ui.get_rows().row_count(), 1);
    ui.invoke_move_caret(long.len() as i32);
    tick();
    for c in [enter.as_str(), "x", "y"] {
        press(&[], c);
    }
    assert_eq!(ui.get_rows().row_count(), 2);
    assert_eq!(body(), format!("{long}\nxy"));

    let wait = || {
        for _ in 0..200 {
            tick();
            if !ui.get_busy() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("navigation timed out");
    };
    let first = ui.get_note_id();
    press(&ctrl, "n");
    wait();
    assert_ne!(ui.get_note_id(), first);
    press(&ctrl, "k");
    wait();
    assert!(ui.get_listing());
    press(&[], "c");
    wait();
    assert_eq!(ui.get_query(), "c");

    press(&[], &key(Key::Backspace));
    wait();
    let count = ui.get_notes().row_count();
    press(&ctrl, &key(Key::Tab));
    wait();
    assert!(!ui.get_listing());
    press(&ctrl, &key(Key::Tab));
    wait();
    press(&ctrl, &key(Key::Backspace));
    wait();
    assert_eq!(ui.get_notes().row_count(), count - 1);
    let next = ui.get_notes().row_data(0).unwrap().id;
    press(&[], &key(Key::Return));
    wait();
    assert!(!ui.get_listing());
    assert_eq!(ui.get_note_id(), next);
    ui.hide().unwrap();
}

mod storage;
use slint::{ComponentHandle, Model, ModelRc, VecModel};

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
        in property <bool> primary;
        in property <bool> danger;
        callback clicked();
        accessible-role: button;
        accessible-label: label;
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
        HorizontalLayout {
            padding-left: 16px; padding-right: 16px; spacing: 8px;
            Image { source: root.glyph; width: 20px; colorize: root.ink; image-fit: contain; }
            if !root.icon-only: Label { text: root.label; color: root.ink; font-family: root.font-family; }
        }
        hit := TouchArea { enabled: root.enabled; clicked => { root.clicked(); } }
    }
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
    export struct Line { content: string, task: bool, done: bool, heading: bool }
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
        changed note-id => { root.finding = 0; root.found-row = -1; keys.focus(); }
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
        callback add(bool);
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
                    Action { label: "New Note"; glyph: @image-url("../assets/icons/icon_new_note.svg"); primary: true; enabled: !root.busy;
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
                        Action { label: "Add Checklist Item"; glyph: @image-url("../assets/icons/icon_checklist.svg"); enabled: !root.busy; clicked => { root.add(false); } }
                        Action { label: "Add Heading"; glyph: @image-url("../assets/icons/icon_heading.svg"); enabled: !root.busy; clicked => { root.add(true); } }
                        Rectangle { horizontal-stretch: 1; }
                        Action { label: "Move to Trash"; glyph: @image-url("../assets/icons/icon_trash.svg"); danger: true; enabled: !root.busy;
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
                                        text: field.open ? @markdown("") : root.shown(row.content, row.done);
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
                                            if (e.modifiers.control || e.text == Key.Return || e.text == Key.Tab || e.text == Key.Backtab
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
                                        changed has-focus => { if !self.has-focus { root.flush-soon(); } }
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
        }
    }
}

fn update(editor: &Editor) {
    let body = editor.get_body();
    // Slint lays out a whole field on every key, so long ones make typing lag.
    let blocks = notey_core::blocks(&body, 4000);
    let mut count = 0;
    let lines: Vec<_> = blocks
        .iter()
        .map(|b| {
            let text = &body[b.start as usize..b.end as usize];
            count += text.split_whitespace().count();
            Line {
                content: text.into(),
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
    editor.set_count(count as i32);
    let rows = editor.get_rows();
    if rows.row_count() == lines.len() {
        for (i, line) in lines.into_iter().enumerate() {
            if rows.row_data(i).as_ref() != Some(&line) {
                rows.set_row_data(i, line);
            }
        }
    } else {
        editor.set_rows(ModelRc::new(VecModel::from(lines)));
    }
    editor.set_rendered_source(body);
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
    let spans: Vec<_> = ui.get_spans().iter().collect();
    // A caret inside a hidden marker lands at the start of its text.
    if let Some(i) = spans.iter().position(|s| to <= s.end) {
        ui.set_caret_anchor((from - spans[i].start).max(0));
        ui.set_caret((to - spans[i].start).max(0));
        ui.set_caret_row(i as i32);
    }
    // New rows create new fields, which take the caret as they appear.
    ui.set_rows(ModelRc::new(VecModel::from_iter(ui.get_rows().iter())));
}

/// Applies a SPEC-EDITOR shortcut or list key to a selection in one row. Returns false for any other key.
fn format(ui: &Editor, index: i32, from: i32, to: i32, key: &str, shift: bool) -> bool {
    use notey_core::edit::{BlockKind::*, EditCommand, Style, apply};
    let source = ui.get_body();
    let index = index as usize;
    let (Some(row), Some(span)) = (
        ui.get_rows().row_data(index),
        ui.get_spans().row_data(index),
    ) else {
        return false;
    };
    // Row offsets only fit the text they were built from.
    if source != ui.get_rendered_source() {
        return false;
    }
    let chars = |byte: i32| source[..byte as usize].chars().count();
    let (from, to) = (span.start + from, span.start + to);
    let (start, end) = (chars(from), chars(to));
    let inline = |style| EditCommand::ToggleInline { start, end, style };
    let line = source[..to as usize].matches('\n').count();
    let block = |kind| EditCommand::SetBlockType { line, kind };
    let key_is = |k: slint::platform::Key| slint::SharedString::from(k) == key;
    let structure = if key == "\n" {
        Some(EditCommand::NewLine { start, end })
    } else if key_is(slint::platform::Key::Backspace) && span.start > 0 && !shift {
        Some(if row.heading || row.task {
            block(Paragraph)
        } else {
            let text = String::new();
            let windows = source[..from as usize].ends_with("\r\n");
            let start = start - 1 - usize::from(windows);
            EditCommand::ReplaceRange { start, end, text }
        })
    } else if key_is(slint::platform::Key::Tab) || key_is(slint::platform::Key::Backtab) {
        let indent = |line: usize| {
            let text = source.split('\n').nth(line)?;
            notey_core::edit::list_marker(text).map(|(indent, _)| indent)
        };
        let Some(depth) = indent(line) else {
            return false;
        };
        let (start_line, end_line) = (line, line);
        if key_is(slint::platform::Key::Backtab) {
            Some(EditCommand::Outdent {
                start_line,
                end_line,
            })
        } else if line > 0 && indent(line - 1).is_some_and(|above| above >= depth) {
            Some(EditCommand::Indent {
                start_line,
                end_line,
            })
        } else {
            // Deeper than its parent it would turn into a code block.
            return true;
        }
    } else {
        None
    };
    if let Some(command) = structure {
        let Ok(result) = apply(&source, command) else {
            return false;
        };
        // These keys only change text before the caret, so it keeps its distance from the end.
        let caret = (result.text.len() + to as usize).saturating_sub(source.len());
        let first = source[..to as usize].rfind('\n').map_or(0, |i| i + 1);
        let outdent = key_is(slint::platform::Key::Backtab);
        let caret = if outdent { caret.max(first) } else { caret };
        apply_edit(ui, result.text);
        place_caret(ui, caret as i32, caret as i32);
        return true;
    }
    let link = key == "l" && !shift;
    // shortcut: shifted keys match a US layout, use physical keys if other layouts are reported.
    let command = match (key, shift) {
        ("b", false) => inline(Style::Bold),
        ("i", false) => inline(Style::Italic),
        ("X" | "x", true) => inline(Style::Strike),
        ("e", false) => inline(Style::Code),
        ("E" | "e", true) => block(CodeBlock),
        (">" | ".", true) => block(Quote),
        ("1", false) => block(Heading(1)),
        ("2", false) => block(Heading(2)),
        ("3", false) => block(Heading(3)),
        ("0", false) => block(Paragraph),
        ("&" | "7", true) => block(NumberedList),
        ("*" | "8", true) => block(BulletList),
        // Reapplying would clear a ticked box.
        ("(" | "9", true) if row.task => return true,
        ("(" | "9", true) => block(Checklist),
        ("l", false) => EditCommand::InsertLink {
            start,
            end,
            url: "https://".into(),
        },
        _ => return false,
    };
    match apply(&source, command) {
        Ok(result) => {
            let byte = |chars: usize| {
                let text = &result.text;
                text.char_indices().nth(chars).map_or(text.len(), |c| c.0) as i32
            };
            // Leave the caret inside the link's address.
            let back = usize::from(link);
            let (from, to) = (byte(result.sel_start - back), byte(result.sel_end - back));
            apply_edit(ui, result.text);
            place_caret(ui, from, to);
        }
        Err(e) => ui.set_edit_warning(e.into()),
    }
    true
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
            let mut source = ui.get_body().to_string();
            source.replace_range(span.start as usize..span.end as usize, &text);
            let caret = span.start + caret;
            let count = ui.get_rows().row_count();
            apply_edit(&ui, source);
            let rows = ui.get_rows();
            // Another block now holds the caret, or every field was rebuilt.
            let index = index as usize;
            let moved = rows.row_data(index).is_none_or(|r| r.content != text)
                || ui.get_spans().row_data(index).unwrap().start != span.start;
            if moved || rows.row_count() != count {
                place_caret(&ui, caret, caret);
            }
        }
    });
    let weak = ui.as_weak();
    ui.on_add(move |heading| {
        if let Some(ui) = weak.upgrade() {
            let mut source = ui.get_body().to_string();
            if !source.is_empty() && !source.ends_with('\n') {
                source.push('\n');
            }
            source.push_str(if heading { "# " } else { "- [ ] " });
            apply_edit(&ui, source);
        }
    });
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
    });
    let weak = ui.as_weak();
    ui.on_end_find(move || {
        let Some(ui) = weak.upgrade() else { return };
        ui.set_finding(0);
        let row = ui.get_found_row();
        ui.set_found_row(-1);
        // Leaves the match selected and ready to edit.
        let span = ui
            .get_spans()
            .row_data(row.max(0) as usize)
            .filter(|_| row >= 0);
        let (from, to) = (ui.get_caret_anchor(), ui.get_caret());
        match span {
            Some(span) => place_caret(&ui, span.start + from, span.start + to),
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
        let draft =
            notey_core::vault::Draft::open_editor(&storage::default_path()?, std::env::consts::OS)?;
        storage::attach(&ui, draft);
    }
    update(&ui);
    Ok(ui.run()?)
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
    ui.invoke_add(true);
    assert!(ui.get_rows().row_data(0).unwrap().heading);
    ui.window().set_size(slint::LogicalSize::new(900., 700.));
    ui.invoke_edit(0, "Title".into(), 5);
    assert_eq!(ui.get_body().as_str(), "# Title");
    ui.invoke_add(false);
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
        for _ in 0..100 {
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
    for _ in 0..100 {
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
        for _ in 0..150 {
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
    press(&[], "x");
    assert_eq!(body(), "[site](https://x)");
    press(&both, "(");
    assert_eq!(body(), "- [ ] [site](https://x)");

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

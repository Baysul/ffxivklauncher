//! A single-line text field with selection, clipboard and input methods.
//!
//! Adapted from GPUI 0.3's `examples/input.rs` (Apache-2.0). Added: hidden text, a digits-only
//! kind, scrolling of long text, and events for the owner.
use crate::{
    look::Look,
    ui::{r, ring},
};
use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, ElementId, ElementInputHandler, Entity,
    EntityInputHandler, EventEmitter, FocusHandle, Focusable, GlobalElementId, KeyBinding,
    LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point,
    Role, ShapedLine, SharedString, Style, TextRun, UTF16Selection, UnderlineStyle, Window,
    actions, div, fill, point, prelude::*, px, relative, size,
};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation as _;

actions!(
    text_input,
    [
        Backspace,
        BackspaceWord,
        Delete,
        Left,
        Right,
        WordLeft,
        WordRight,
        SelectLeft,
        SelectRight,
        SelectHome,
        SelectEnd,
        SelectAll,
        Home,
        End,
        Paste,
        Cut,
        Copy,
        Submit,
    ]
);

const CONTEXT: &str = "TextInput";
/// Drawn for each hidden character.
const DOT: &str = "•";

pub fn bind_keys(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, context),
        KeyBinding::new("shift-backspace", Backspace, context),
        KeyBinding::new("ctrl-backspace", BackspaceWord, context),
        KeyBinding::new("delete", Delete, context),
        KeyBinding::new("left", Left, context),
        KeyBinding::new("right", Right, context),
        KeyBinding::new("ctrl-left", WordLeft, context),
        KeyBinding::new("ctrl-right", WordRight, context),
        KeyBinding::new("shift-left", SelectLeft, context),
        KeyBinding::new("shift-right", SelectRight, context),
        KeyBinding::new("shift-home", SelectHome, context),
        KeyBinding::new("shift-end", SelectEnd, context),
        KeyBinding::new("ctrl-a", SelectAll, context),
        KeyBinding::new("ctrl-v", Paste, context),
        KeyBinding::new("shift-insert", Paste, context),
        KeyBinding::new("ctrl-c", Copy, context),
        KeyBinding::new("ctrl-insert", Copy, context),
        KeyBinding::new("ctrl-x", Cut, context),
        KeyBinding::new("home", Home, context),
        KeyBinding::new("end", End, context),
        KeyBinding::new("enter", Submit, context),
    ]);
}

pub enum InputEvent {
    /// The text changed.
    Changed,
    /// Enter was pressed.
    Submitted,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Plain,
    /// Hidden unless `set_shown`. Never leaves the field by copying, shown or not.
    Secret,
    /// At most this many digits.
    Digits(usize),
}

pub struct TextInput {
    focus_handle: FocusHandle,
    kind: Kind,
    /// The name for screen readers, in the present language.
    label: fn() -> SharedString,
    /// As high as a button, and the name stands in it while it is empty.
    is_small: bool,
    shown: bool,
    /// What is wrong with the content, for screen readers. The field is outlined.
    problem: Option<SharedString>,
    content: SharedString,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    last_layout: Option<ShapedLine>,
    last_bounds: Option<Bounds<Pixels>>,
    /// How far the text is shifted left so that the cursor stays visible.
    scroll_x: Pixels,
    is_selecting: bool,
}

impl EventEmitter<InputEvent> for TextInput {}

impl TextInput {
    /// For a row with others. The name stands in it while it is empty.
    pub fn small(label: fn() -> SharedString, text: String, cx: &mut Context<Self>) -> Self {
        let end = text.len();
        Self {
            is_small: true,
            content: text.into(),
            selected_range: end..end,
            ..Self::new(Kind::Plain, label, cx)
        }
    }

    pub fn new(kind: Kind, label: fn() -> SharedString, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle().tab_stop(true),
            kind,
            label,
            is_small: false,
            shown: false,
            problem: None,
            content: SharedString::default(),
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            last_bounds: None,
            scroll_x: px(0.),
            is_selecting: false,
        }
    }

    pub fn text(&self) -> &str {
        &self.content
    }

    pub fn set_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.content = text.into();
        let end = self.content.len();
        self.selected_range = end..end;
        self.marked_range = None;
        cx.notify();
    }

    pub fn shown(&self) -> bool {
        self.shown
    }

    pub fn set_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.shown = shown;
        // The offsets of the last layout belong to the other form of the text.
        self.last_layout = None;
        self.scroll_x = px(0.);
        cx.notify();
    }

    pub fn problem(&self) -> Option<SharedString> {
        self.problem.clone()
    }

    pub fn set_problem(&mut self, problem: Option<SharedString>, cx: &mut Context<Self>) {
        if self.problem != problem {
            self.problem = problem;
            cx.notify();
        }
    }

    fn hidden(&self) -> bool {
        self.kind == Kind::Secret && !self.shown
    }

    /// What is drawn.
    fn display(&self) -> SharedString {
        if self.hidden() {
            DOT.repeat(self.content.graphemes(true).count()).into()
        } else {
            self.content.clone()
        }
    }

    /// The place in the drawn text for a place in the content.
    fn to_display(&self, offset: usize) -> usize {
        if self.hidden() {
            let before = self.content.grapheme_indices(true);
            before.take_while(|(at, _)| *at < offset).count() * DOT.len()
        } else {
            offset
        }
    }

    fn at_display(&self, offset: usize) -> usize {
        if self.hidden() {
            let mut places = self.content.grapheme_indices(true).map(|(at, _)| at);
            places.nth(offset / DOT.len()).unwrap_or(self.content.len())
        } else {
            offset
        }
    }

    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.previous_boundary(self.cursor_offset()), window, cx);
        } else {
            self.move_to(self.selected_range.start, window, cx);
        }
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.next_boundary(self.selected_range.end), window, cx);
        } else {
            self.move_to(self.selected_range.end, window, cx);
        }
    }

    fn word_left(&mut self, _: &WordLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.previous_word(self.cursor_offset()), window, cx);
    }

    fn word_right(&mut self, _: &WordRight, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.next_word(self.cursor_offset()), window, cx);
    }

    fn select_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_boundary(self.cursor_offset()), window, cx);
    }

    fn select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_boundary(self.cursor_offset()), window, cx);
    }

    fn select_home(&mut self, _: &SelectHome, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(0, window, cx);
    }

    fn select_end(&mut self, _: &SelectEnd, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.content.len(), window, cx);
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
        self.select_to(self.content.len(), window, cx);
    }

    fn home(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
    }

    fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.content.len(), window, cx);
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        self.remove_to(self.previous_boundary(self.cursor_offset()), window, cx);
    }

    fn backspace_word(&mut self, _: &BackspaceWord, window: &mut Window, cx: &mut Context<Self>) {
        self.remove_to(self.previous_word(self.cursor_offset()), window, cx);
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        self.remove_to(self.next_boundary(self.cursor_offset()), window, cx);
    }

    /// Removes the selection, or what is between the cursor and `offset`.
    fn remove_to(&mut self, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            if self.cursor_offset() == offset {
                return;
            }
            self.select_to(offset, window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle, cx);
        if event.click_count > 1 {
            self.select_all(&SelectAll, window, cx);
            return;
        }
        self.is_selecting = true;
        let offset = self.index_for_mouse_position(event.position);
        if event.modifiers.shift {
            self.select_to(offset, window, cx);
        } else {
            self.move_to(offset, window, cx);
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_selecting {
            self.select_to(self.index_for_mouse_position(event.position), window, cx);
        }
    }

    fn on_middle_click(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle, cx);
        self.move_to(self.index_for_mouse_position(event.position), window, cx);
        if let Some(text) = cx.read_from_primary().and_then(|item| item.text()) {
            self.insert_pasted(&text, window, cx);
        }
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.insert_pasted(&text, window, cx);
        }
    }

    /// Copied text often ends with a line break, which would make a password wrong.
    fn insert_pasted(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = text.trim_end_matches(['\r', '\n']);
        self.replace_text_in_range(None, text, window, cx);
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if self.kind != Kind::Secret && !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if self.kind != Kind::Secret && !self.selected_range.is_empty() {
            self.copy(&Copy, window, cx);
            self.replace_text_in_range(None, "", window, cx);
        }
    }

    fn move_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        self.selected_range = offset..offset;
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        let (Some(bounds), Some(line)) = (self.last_bounds.as_ref(), self.last_layout.as_ref())
        else {
            return self.content.len();
        };
        let x = position.x - bounds.left() + self.scroll_x;
        self.at_display(line.closest_index_for_x(x))
    }

    fn select_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        if self.selection_reversed {
            self.selected_range.start = offset;
        } else {
            self.selected_range.end = offset;
        }
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;
        for ch in self.content.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }
        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;
        for ch in self.content.chars() {
            if utf8_count >= offset {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }
        utf16_offset
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range_utf16: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range_utf16.start)..self.offset_from_utf16(range_utf16.end)
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        let mut places = self.content.grapheme_indices(true).rev();
        places
            .find_map(|(at, _)| (at < offset).then_some(at))
            .unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        let mut places = self.content.grapheme_indices(true);
        places
            .find_map(|(at, _)| (at > offset).then_some(at))
            .unwrap_or(self.content.len())
    }

    /// Word by word would tell where the words of a password are.
    fn previous_word(&self, offset: usize) -> usize {
        if self.kind == Kind::Secret {
            return 0;
        }
        let mut words = self.content.unicode_word_indices().rev();
        words
            .find_map(|(at, _)| (at < offset).then_some(at))
            .unwrap_or(0)
    }

    fn next_word(&self, offset: usize) -> usize {
        if self.kind == Kind::Secret {
            return self.content.len();
        }
        let mut words = self.content.unicode_word_indices();
        words
            .find_map(|(at, word)| (at + word.len() > offset).then_some(at + word.len()))
            .unwrap_or(self.content.len())
    }

    /// Puts what this kind of field accepts of `new_text` into `range`. Returns its length.
    fn splice(&mut self, range: &Range<usize>, new_text: &str) -> usize {
        let new_text: String = match self.kind {
            Kind::Plain | Kind::Secret => new_text.chars().filter(|c| !c.is_control()).collect(),
            Kind::Digits(most) => {
                let room = most.saturating_sub(self.content.len() - range.len());
                let digits = new_text.chars().filter(char::is_ascii_digit);
                digits.take(room).collect()
            }
        };
        self.content = [
            &self.content[..range.start],
            &new_text,
            &self.content[range.end..],
        ]
        .concat()
        .into();
        new_text.len()
    }

    fn range_to_replace(&self, range_utf16: Option<&Range<usize>>) -> Range<usize> {
        range_utf16
            .map(|range| self.range_from_utf16(range))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone())
    }

    fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.selection_reversed = false;
        self.problem = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.emit(InputEvent::Changed);
        cx.notify();
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        if self.kind == Kind::Secret {
            return None;
        }
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected_range = self.range_from_utf16(&range_utf16);
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.content.encode_utf16().count())
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    /// Input methods remember what is typed, so a password must not go through one.
    fn accepts_text_input(&self, _: &mut Window, _: &mut Context<Self>) -> bool {
        self.kind != Kind::Secret
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.range_to_replace(range_utf16.as_ref());
        let end = range.start + self.splice(&range, new_text);
        self.selected_range = end..end;
        self.marked_range = None;
        self.changed(window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.range_to_replace(range_utf16.as_ref());
        let end = range.start + self.splice(&range, new_text);
        self.marked_range = (end > range.start).then_some(range.start..end);
        let start_utf16 = self.offset_to_utf16(range.start);
        let length_utf16 = self.offset_to_utf16(end) - start_utf16;
        self.selected_range = new_selected_range_utf16.map_or(end..end, |selected| {
            self.range_from_utf16(
                &(start_utf16 + selected.start.min(length_utf16)
                    ..start_utf16 + selected.end.min(length_utf16)),
            )
        });
        self.changed(window, cx);
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let line = self.last_layout.as_ref()?;
        if line.text != self.display() {
            return None;
        }
        let range = self.range_from_utf16(&range_utf16);
        let left = bounds.left() - self.scroll_x;
        let x = |offset| left + line.x_for_index(self.to_display(offset));
        Some(Bounds::from_corners(
            point(x(range.start), bounds.top()),
            point(x(range.end), bounds.bottom()),
        ))
    }

    fn selection_bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        self.bounds_for_range(range_utf16, bounds, window, cx)
            .into_iter()
            .collect()
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let x = self.last_bounds?.localize(&point)?.x + self.scroll_x;
        let line = self.last_layout.as_ref()?;
        if line.text != self.display() {
            return None;
        }
        Some(self.offset_to_utf16(self.at_display(line.closest_index_for_x(x))))
    }
}

struct TextElement {
    input: Entity<TextInput>,
}

struct PrepaintState {
    line: Option<ShapedLine>,
    cursor: Option<PaintQuad>,
    selection: Option<PaintQuad>,
    scroll_x: Pixels,
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let input = self.input.read(cx);
        let text = input.display();
        let style = window.text_style();
        let run = TextRun {
            len: text.len(),
            font: style.font(),
            color: style.color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs: Vec<_> = if let Some(marked) = &input.marked_range {
            let marked = input.to_display(marked.start)..input.to_display(marked.end);
            [
                TextRun {
                    len: marked.start,
                    ..run.clone()
                },
                TextRun {
                    len: marked.len(),
                    underline: Some(UnderlineStyle {
                        color: Some(run.color),
                        thickness: px(1.),
                        wavy: false,
                    }),
                    ..run.clone()
                },
                TextRun {
                    len: text.len() - marked.end,
                    ..run
                },
            ]
            .into_iter()
            .filter(|run| run.len > 0)
            .collect()
        } else {
            vec![run]
        };
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window
            .text_system()
            .shape_line(text, font_size, &runs, None);

        let look = *cx.global::<Look>();
        // Keep the cursor inside the field by shifting long text left.
        let cursor = line.x_for_index(input.to_display(input.cursor_offset()));
        let width = bounds.size.width - px(2.);
        let furthest = (line.width() - width).max(px(0.));
        let scroll_x = input
            .scroll_x
            .min(furthest)
            .clamp((cursor - width).max(px(0.)), cursor);
        let left = bounds.left() - scroll_x;
        let (selection, cursor) = if input.selected_range.is_empty() {
            let bar = Bounds::new(
                point(left + cursor, bounds.top()),
                size(px(1.5), bounds.size.height),
            );
            (None, Some(fill(bar, look.ink())))
        } else {
            let x = |offset| left + line.x_for_index(input.to_display(offset));
            let chosen = Bounds::from_corners(
                point(x(input.selected_range.start), bounds.top()),
                point(x(input.selected_range.end), bounds.bottom()),
            );
            (Some(fill(chosen, look.ink_at(0x4d))), None)
        };
        PrepaintState {
            line: Some(line),
            cursor,
            selection,
            scroll_x,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        let Some(line) = prepaint.line.take() else {
            return;
        };
        let focused = focus_handle.is_focused(window);
        window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
            if focused && let Some(selection) = prepaint.selection.take() {
                window.paint_quad(selection);
            }
            let origin = point(bounds.left() - prepaint.scroll_x, bounds.top());
            let height = window.line_height();
            // A line that cannot be painted is missing for one frame. Its text must not be logged.
            let _ = line.paint(origin, height, gpui::TextAlign::Left, None, window, cx);
            if focused
                && window.is_window_active()
                && let Some(cursor) = prepaint.cursor.take()
            {
                window.paint_quad(cursor);
            }
        });
        let scroll_x = prepaint.scroll_x;
        self.input.update(cx, |input, _| {
            input.last_layout = Some(line);
            input.last_bounds = Some(bounds);
            input.scroll_x = scroll_x;
        });
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = *cx.global::<Look>();
        let focused = self.focus_handle.is_focused(window);
        let (role, value) = match self.kind {
            // Its content is not given to screen readers, shown or not.
            Kind::Secret => (Role::PasswordInput, None),
            Kind::Plain => (Role::TextInput, Some(self.content.clone())),
            Kind::Digits(_) => (Role::NumberInput, Some(self.content.clone())),
        };
        let label = (self.label)();
        let (height, edge, size) = if self.is_small {
            (34., 10., 14.)
        } else {
            (44., 14., 15.)
        };
        let hint = (self.is_small && self.content.is_empty()).then(|| label.clone());
        div()
            .id("field")
            .role(role)
            .aria_label(label)
            .when_some(value, |s, value| s.aria_value(value))
            .when_some(self.problem.clone(), |s, problem| {
                s.aria_description(problem)
            })
            // Selecting text must not drag the window.
            .block_mouse_except_scroll()
            .relative()
            .flex()
            .items_center()
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::backspace_word))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::word_left))
            .on_action(cx.listener(Self::word_right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_home))
            .on_action(cx.listener(Self::select_end))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(|_, _: &Submit, _, cx| cx.emit(InputEvent::Submitted)))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_down(MouseButton::Middle, cx.listener(Self::on_middle_click))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .w_full()
            .h(r(height))
            .pl(r(edge))
            // The button that shows the password is over the end of its field.
            .pr(r(if self.kind == Kind::Secret { 42. } else { edge }))
            .rounded(r(if self.is_small { 8. } else { 9. }))
            .border_1()
            .border_color(if self.problem.is_some() {
                look.wait
            } else {
                look.border
            })
            .bg(if focused && !look.light {
                look.wash(0x1c)
            } else {
                look.card
            })
            .text_size(r(size))
            .children(hint.map(|hint| div().absolute().text_color(look.soft()).child(hint)))
            .child(TextElement { input: cx.entity() })
            // The outline covers the border, which is 1 px wide.
            .when(focused, |s| s.child(ring(-2., 10., &look)))
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

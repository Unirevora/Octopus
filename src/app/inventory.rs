//! Creative catalog navigation and transient pointer state. A move only writes
//! the hotbar on drop, so cancelling or saving midway never loses the source.
use super::*;
use crate::block::{
    inventory_tab_for_block, inventory_tab_items, is_selectable, BLOCK_COUNT, INVENTORY_TAB_COUNT,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum Hit {
    #[default]
    Panel,
    Outside,
    Tab(usize),
    Item(usize),
    Slot(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    Copy(BlockId),
    Move(usize),
}

#[derive(Default)]
struct Search {
    query: String,
    matches: Vec<BlockId>,
}

#[derive(Default)]
pub(super) struct Inventory {
    pub(super) tab: usize,
    pub(super) cursor: usize,
    pub(super) scroll: usize,
    hover: Hit,
    pressed: Option<Hit>,
    picked: Option<Pick>,
    search: Option<Search>,
}

impl Inventory {
    pub(super) fn items(&self) -> &[BlockId] {
        match &self.search {
            Some(search) => &search.matches,
            None => inventory_tab_items(self.tab),
        }
    }

    pub(super) fn searching(&self) -> bool {
        self.search.is_some()
    }

    pub(super) fn append_query(&mut self, text: &str) {
        let search = self.search.get_or_insert_with(Search::default);
        let remaining = 48usize.saturating_sub(search.query.chars().count());
        search
            .query
            .extend(text.chars().filter(|ch| !ch.is_control()).take(remaining));
        let normalized = commands::normalize_input(&search.query)
            .to_ascii_lowercase()
            .replace(['_', '-'], " ");
        let query = normalized.strip_prefix("minecraft:").unwrap_or(&normalized);
        // Give exact command aliases (including "glasspane" and Chinese
        // variants) priority over substring results such as stained panes.
        let exact = commands::parse_block_hotbar(query);
        search.matches.clear();
        search.matches.extend(exact);
        for id in (0..BLOCK_COUNT).filter(|&id| is_selectable(id) && Some(id) != exact) {
            let info = def(id);
            if query.is_empty()
                || info.name_zh.contains(query)
                || info
                    .name_en
                    .as_bytes()
                    .windows(query.len())
                    .any(|part| part.eq_ignore_ascii_case(query.as_bytes()))
            {
                search.matches.push(id);
            }
        }
        self.cursor = 0;
        self.scroll = 0;
        self.cancel_press();
    }

    fn focus(&mut self, tab: usize, selected: Option<BlockId>, rows: usize) {
        self.search = None;
        self.tab = tab;
        self.cursor = self
            .items()
            .iter()
            .position(|&id| Some(id) == selected)
            .unwrap_or(0);
        self.scroll = 0;
        self.resize(rows);
    }

    pub(super) fn cancel_press(&mut self) {
        self.pressed = None;
        self.hover = Hit::Panel;
    }

    pub(super) fn resize(&mut self, rows: usize) {
        self.cancel_press();
        let visible = overlays::inventory_visible_rows(rows);
        let row = self.cursor / 9;
        self.scroll = self
            .scroll
            .clamp((row + 1).saturating_sub(visible), row)
            .min(overlays::inventory_scroll_limit(rows, self.items().len()));
    }

    fn navigate(&mut self, dx: i32, dy: i32, rows: usize) {
        let len = self.items().len();
        if len == 0 {
            return;
        }
        self.cursor = if dx != 0 {
            (self.cursor as i32 + dx).rem_euclid(len as i32) as usize
        } else {
            let row = (self.cursor as i32 / 9 + dy).rem_euclid(len.div_ceil(9) as i32);
            (row as usize * 9 + self.cursor % 9).min(len - 1)
        };
        self.resize(rows);
        audio::play(Sound::UiMove);
    }

    fn scroll_by(&mut self, delta: i32, rows: usize) -> bool {
        let len = self.items().len();
        let limit = overlays::inventory_scroll_limit(rows, len);
        if limit == 0 {
            return false;
        }
        self.cancel_press();
        let next = (self.scroll as i32 + delta).clamp(0, limit as i32) as usize;
        if next != self.scroll {
            self.scroll = next;
            let end = next + overlays::inventory_visible_rows(rows) - 1;
            let row = (self.cursor / 9).clamp(next, end);
            self.cursor = (row * 9 + self.cursor % 9).min(len - 1);
            audio::play(Sound::UiMove);
        }
        true
    }

    fn hit(&self, cols: usize, rows: usize, x: i32, y: i32) -> Hit {
        if !overlays::inventory_panel_rect(cols, rows).contains(x, y) {
            return Hit::Outside;
        }
        if let Some(tab) = overlays::inventory_tab_at(cols, rows, x, y) {
            return Hit::Tab(tab);
        }
        if let Some(slot) = overlays::inventory_hotbar_at(cols, rows, x, y) {
            return Hit::Slot(slot);
        }
        if let Some(cell) = overlays::inventory_slot_at(cols, rows, x, y) {
            let index = self.scroll * 9 + cell;
            if index < self.items().len() {
                return Hit::Item(index);
            }
        }
        Hit::Panel
    }

    fn update_hover(&mut self, hit: Hit) {
        self.hover = hit;
        if let Hit::Item(index) = hit {
            self.cursor = index;
        }
    }

    fn hover_slot(&self) -> Option<usize> {
        match self.hover {
            Hit::Slot(slot) => Some(slot),
            _ => None,
        }
    }

    pub(super) fn hover_tab(&self) -> Option<usize> {
        match self.hover {
            Hit::Tab(tab) => Some(tab),
            _ => None,
        }
    }
}

impl App {
    pub(super) fn show_inventory(&mut self) {
        self.mode = Mode::Inventory;
        self.clear_target();
        self.clear_input();
        let selected = self.hotbar[self.slot];
        self.inventory = Inventory::default();
        self.inventory.focus(
            selected.map_or(0, inventory_tab_for_block),
            selected,
            self.viewport_rows,
        );
    }

    pub(super) fn select_slot(&mut self, slot: usize) {
        if self.slot != slot {
            self.slot = slot;
            audio::play(Sound::UiMove);
        }
    }

    pub(super) fn cycle_slot(&mut self, delta: i32) {
        self.select_slot((self.slot as i32 + delta).rem_euclid(9) as usize);
    }

    pub(super) fn clear_slot(&mut self, slot: usize) {
        self.inventory.picked = None;
        if self.hotbar[slot].take().is_some() {
            audio::play(Sound::UiBack);
        }
    }

    /// Middle click and /give prefer existing items, then a free slot.
    pub(super) fn equip_block(&mut self, block: BlockId) -> bool {
        if !is_selectable(block) {
            return false;
        }
        if self.hotbar[self.slot] != Some(block) {
            let existing = self.hotbar.iter().position(|&id| id == Some(block));
            self.slot = existing
                .or_else(|| {
                    (0..9)
                        .map(|i| (self.slot + i) % 9)
                        .find(|&i| self.hotbar[i].is_none())
                })
                .unwrap_or(self.slot);
            self.hotbar[self.slot] = Some(block);
        }
        true
    }

    pub(super) fn pick_target(&mut self) {
        self.refresh_target();
        if let Some(hit) = self.target {
            if self.equip_block(crate::block::canonical(hit.block)) {
                audio::play(Sound::UiMove);
            } else {
                self.toast("该方块无法加入快捷栏", ToastTone::Info);
            }
        }
    }

    pub(super) fn select_inventory_tab(&mut self, tab: usize) {
        if self.inventory.tab != tab || self.inventory.searching() {
            self.inventory
                .focus(tab, self.hotbar[self.slot], self.viewport_rows);
            audio::play(Sound::Page);
        }
    }

    fn cycle_inventory_tab(&mut self, delta: i32) {
        let next = (self.inventory.tab as i32 + delta).rem_euclid(INVENTORY_TAB_COUNT as i32);
        self.select_inventory_tab(next as usize);
    }

    fn drop_in_slot(&mut self, pick: Pick, slot: usize) {
        match pick {
            Pick::Copy(block) => self.hotbar[slot] = Some(block),
            Pick::Move(from) => self.hotbar.swap(from, slot),
        }
        self.inventory.picked = None;
        audio::play(Sound::UiConfirm);
    }

    fn pick_for_hit(&self, hit: Hit) -> Option<Pick> {
        match hit {
            Hit::Item(index) => self.inventory.items().get(index).copied().map(Pick::Copy),
            Hit::Slot(slot) if self.hotbar[slot].is_some() => Some(Pick::Move(slot)),
            _ => None,
        }
    }

    fn assign_inventory_slot(&mut self, slot: usize) -> bool {
        let source = self
            .inventory
            .picked
            .or_else(|| match self.inventory.hover {
                Hit::Slot(from) => Some(Pick::Move(from)),
                _ => self.pick_for_hit(Hit::Item(self.inventory.cursor)),
            });
        if let Some(pick) = source {
            self.drop_in_slot(pick, slot);
            true
        } else {
            audio::play(Sound::Deny);
            false
        }
    }

    fn fill_free_slot(&mut self, index: usize) {
        let Some(pick) = self.pick_for_hit(Hit::Item(index)) else {
            return;
        };
        if let Some(slot) = self.hotbar.iter().position(Option::is_none) {
            self.drop_in_slot(pick, slot);
        } else {
            self.toast("快捷栏已满，右键可清空一格", ToastTone::Warn);
            audio::play(Sound::Deny);
        }
    }

    pub(super) fn handle_inventory_key(&mut self, key: KeyEvent) {
        let fresh = key.kind == KeyEventKind::Press;
        let rows = self.viewport_rows;
        let step = overlays::inventory_visible_rows(rows)
            .saturating_sub(1)
            .max(1) as i32;
        if self.inventory.searching() {
            let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
            match key.code {
                KeyCode::Esc if fresh => {
                    self.select_inventory_tab(self.inventory.tab);
                    return;
                }
                KeyCode::Backspace => {
                    if let Some(search) = &mut self.inventory.search {
                        if ctrl {
                            search.query.clear();
                        } else {
                            search.query.pop();
                        }
                        self.inventory.append_query("");
                    }
                    return;
                }
                KeyCode::Char('v' | 'V') if ctrl => {
                    if let Some(text) = pointer::clipboard_text() {
                        self.inventory.append_query(&text);
                    }
                    return;
                }
                KeyCode::Char('1'..='9') => {}
                KeyCode::Char(ch) => {
                    if !ctrl {
                        self.inventory.append_query(ch.encode_utf8(&mut [0; 4]));
                    }
                    return;
                }
                _ => {}
            }
        }
        match canonical_key(key.code) {
            KeyCode::Char('/' | '／' | '、') if fresh => {
                self.inventory.picked = None;
                self.inventory.append_query("");
            }
            KeyCode::Esc | KeyCode::Char('e') if fresh => {
                self.enter_playing();
                audio::play(Sound::UiBack);
            }
            KeyCode::Tab if fresh => self.cycle_inventory_tab(1),
            KeyCode::BackTab if fresh => self.cycle_inventory_tab(-1),
            KeyCode::Left | KeyCode::Char('a') => self.inventory.navigate(-1, 0, rows),
            KeyCode::Right | KeyCode::Char('d') => self.inventory.navigate(1, 0, rows),
            KeyCode::Up | KeyCode::Char('w') => self.inventory.navigate(0, -1, rows),
            KeyCode::Down | KeyCode::Char('s') => self.inventory.navigate(0, 1, rows),
            KeyCode::PageUp => {
                self.inventory.scroll_by(-step, rows);
            }
            KeyCode::PageDown => {
                self.inventory.scroll_by(step, rows);
            }
            KeyCode::Enter if fresh && key.modifiers.contains(KeyModifiers::SHIFT) => {
                self.fill_free_slot(self.inventory.cursor);
            }
            KeyCode::Enter | KeyCode::Char(' ') if fresh => {
                if self.assign_inventory_slot(self.slot) {
                    self.enter_playing();
                }
            }
            KeyCode::Char(c @ '1'..='9') if fresh => {
                self.assign_inventory_slot((c as u8 - b'1') as usize);
            }
            KeyCode::Delete | KeyCode::Char('q') if fresh => {
                self.clear_slot(self.inventory.hover_slot().unwrap_or(self.slot));
            }
            _ => {}
        }
    }

    fn inventory_hit(&self, x: u16, y: u16) -> Hit {
        self.inventory
            .hit(self.viewport_cols, self.viewport_rows, x as i32, y as i32)
    }

    pub(super) fn inventory_wheel(&mut self, delta: i32, pos: (u16, u16)) {
        let tab_strip =
            !self.inventory.searching() && matches!(self.inventory_hit(pos.0, pos.1), Hit::Tab(_));
        if tab_strip
            || (!self.inventory.scroll_by(delta, self.viewport_rows) && !self.inventory.searching())
        {
            self.cycle_inventory_tab(delta);
        }
        self.inventory
            .update_hover(self.inventory_hit(pos.0, pos.1));
    }

    fn click_inventory(&mut self, hit: Hit) {
        match hit {
            Hit::Tab(index) => self.select_inventory_tab(index),
            Hit::Slot(slot) => {
                if let Some(pick) = self.inventory.picked {
                    self.drop_in_slot(pick, slot);
                } else {
                    self.inventory.picked = self.pick_for_hit(hit);
                    self.select_slot(slot);
                }
            }
            Hit::Item(_) => {
                self.inventory.picked = self.pick_for_hit(hit);
                audio::play(Sound::UiMove);
            }
            Hit::Outside => {
                if self.inventory.picked.take().is_none() {
                    self.enter_playing();
                }
                audio::play(Sound::UiBack);
            }
            Hit::Panel => self.inventory.picked = None,
        }
    }

    pub(super) fn handle_inventory_mouse(&mut self, mouse: MouseEvent) {
        let hit = self.inventory_hit(mouse.column, mouse.row);
        self.inventory.update_hover(hit);
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if let Hit::Item(index) = hit {
                    if mouse.modifiers.contains(KeyModifiers::SHIFT) {
                        self.inventory.pressed = None;
                        self.fill_free_slot(index);
                        return;
                    }
                }
                self.inventory.pressed = Some(hit);
            }
            MouseEventKind::Up(MouseButton::Left) => {
                let Some(start) = self.inventory.pressed.take() else {
                    return;
                };
                if start == hit {
                    self.click_inventory(hit);
                } else if let (Some(pick), Hit::Slot(slot)) = (self.pick_for_hit(start), hit) {
                    self.drop_in_slot(pick, slot);
                }
            }
            MouseEventKind::Down(MouseButton::Right) => {
                self.inventory.pressed = None;
                if let Hit::Slot(slot) = hit {
                    self.clear_slot(slot);
                } else {
                    self.inventory.picked = None;
                }
            }
            _ => {}
        }
    }

    pub(super) fn draw_inventory(&self, canvas: &mut Canvas) {
        let inv = &self.inventory;
        let pick = inv
            .pressed
            .and_then(|hit| self.pick_for_hit(hit))
            .or(inv.picked);
        let carried = match pick {
            Some(Pick::Copy(block)) => Some(block),
            Some(Pick::Move(slot)) => self.hotbar[slot],
            None => None,
        };
        overlays::draw_inventory(
            canvas,
            &overlays::InventoryView {
                search: inv
                    .search
                    .as_ref()
                    .map(|search| (search.query.as_str(), search.matches.as_slice())),
                tab: inv.tab,
                cursor: inv.cursor,
                scroll_row: inv.scroll,
                hover_tab: inv.hover_tab(),
                hover_slot: inv.hover_slot(),
                carried,
                hotbar: self.hotbar,
                slot: self.slot,
                octant: self.glyphs == GlyphMode::Octant,
            },
        );
    }
}

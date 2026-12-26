//! Most of a 512 MiB world consists of natural blocks with IDs below 255.
//! Keep the hot lookup byte-sized and allocate extra pages only where needed.
use crate::block::BlockId;
use std::collections::HashMap;
use std::ops::{Deref, DerefMut};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

/// A full save borrows the entire dense map until compression finishes.
/// A concurrent edit detaches the live buffer, but preserves its cache
/// identity so the renderer can keep using incremental grid updates.
pub(super) struct BlockBuffer {
    id: usize,
    bytes: Arc<Vec<u8>>,
}
impl BlockBuffer {
    fn shared(bytes: Arc<Vec<u8>>) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            bytes,
        }
    }
    pub(super) fn id(&self) -> usize {
        self.id
    }
    pub(super) fn snapshot(&self) -> Arc<Vec<u8>> {
        Arc::clone(&self.bytes)
    }
}
impl From<Vec<u8>> for BlockBuffer {
    fn from(bytes: Vec<u8>) -> Self {
        Self::shared(Arc::new(bytes))
    }
}
impl Clone for BlockBuffer {
    fn clone(&self) -> Self {
        Self::shared(self.snapshot())
    }
}
impl Deref for BlockBuffer {
    type Target = [u8];
    fn deref(&self) -> &Self::Target {
        self.bytes.as_slice()
    }
}
impl DerefMut for BlockBuffer {
    fn deref_mut(&mut self) -> &mut Self::Target {
        Arc::make_mut(&mut self.bytes).as_mut_slice()
    }
}

pub(super) const EXTENDED: u8 = u8::MAX;
const PAGE: usize = 256;

#[derive(Clone, Default)]
pub(crate) struct ExtendedBlocks {
    pages: HashMap<usize, Box<[BlockId; PAGE]>>,
}

impl ExtendedBlocks {
    pub(super) fn shaped_cells(&self) -> impl Iterator<Item = (u32, BlockId)> + '_ {
        self.pages.iter().flat_map(|(&page, ids)| {
            ids.iter().enumerate().filter_map(move |(cell, &id)| {
                (id >= crate::block::SHAPE_START).then_some(((page * PAGE + cell) as u32, id))
            })
        })
    }

    pub(super) fn get(&self, index: usize) -> BlockId {
        self.pages[&(index / PAGE)][index % PAGE]
    }

    pub(super) fn insert(&mut self, index: usize, id: BlockId) {
        debug_assert!(id >= BlockId::from(EXTENDED));
        self.pages
            .entry(index / PAGE)
            .or_insert_with(|| Box::new([0; PAGE]))[index % PAGE] = id;
    }

    pub(super) fn remove(&mut self, index: usize) {
        let key = index / PAGE;
        let page = self
            .pages
            .get_mut(&key)
            .expect("missing extended block page");
        page[index % PAGE] = 0;
        if **page == [0; PAGE] {
            self.pages.remove(&key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{LAST_BLOCK_ID, LIGHT_CLASSES, LIGHT_OPAQUE};

    #[test]
    fn full_save_shares_until_edit_and_preserves_grid_identity() {
        let mut map: BlockBuffer = vec![4; 128].into();
        let id = map.id();
        let first = map.snapshot();
        assert_eq!(first.as_ptr(), map.as_ptr());
        assert_ne!(map.clone().id(), id);
        map[15] = 8;
        assert_eq!(map.id(), id);
        assert_eq!((first[15], map[15]), (4, 8));
        assert_ne!(first.as_ptr(), map.as_ptr());
        let live = map.as_ptr();
        map[16] = 9;
        assert_eq!(map.as_ptr(), live);
    }

    #[test]
    fn extended_cube_classes_and_sparse_model_iteration() {
        let mut blocks = ExtendedBlocks::default();
        for id in 255..=LAST_BLOCK_ID {
            if id < crate::block::SHAPE_START {
                assert_eq!(LIGHT_CLASSES[id as usize], LIGHT_OPAQUE);
            }
            blocks.insert(3 * id as usize, id);
        }
        assert_eq!(
            blocks.shaped_cells().count(),
            (LAST_BLOCK_ID + 1 - crate::block::SHAPE_START) as usize
        );
        for id in 255..=LAST_BLOCK_ID {
            let cell = 3 * id as usize;
            assert_eq!(blocks.get(cell), id);
            blocks.remove(cell);
        }
        assert!(blocks.pages.is_empty());
    }
}

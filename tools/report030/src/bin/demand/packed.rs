// A specialization for the bounded driver. The accompanying Symbol is unchanged.
// Numeric order agrees with lexicographic (key, original slot, separator).
#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(transparent)]
pub(super) struct Key(u64);
impl Key {
    // A missing second cut sorts strictly after all live entries.
    pub(super) fn cut((key,slot,marker):super::RawKey)->Self {
        if key==u64::MAX { Self(u64::MAX) } else { Self::pack(key,slot,marker) }
    }
    pub(super) fn pack(key:u64, slot:usize, marker:bool)->Self {
        assert!(key <= u32::MAX as u64 && slot < (1usize<<31));
        Self((key<<32) | ((slot as u64)<<1) | u64::from(marker))
    }
    pub(super) fn key(self)->u64 { self.0>>32 }
    pub(super) fn slot(self)->usize { (self.0 as u32 >> 1) as usize }
    pub(super) fn marker(self)->bool { self.0 & 1 != 0 }
}
impl std::fmt::Debug for Key {
    fn fmt(&self, f:&mut std::fmt::Formatter<'_>)->std::fmt::Result {
        std::fmt::Debug::fmt(&(self.key(),self.slot(),self.marker()),f)
    }
}

#[test]
fn preserves_ties_markers_and_absent_cut() {
    let a=Key::pack(42,7,false);
    let b=Key::pack(42,7,true);
    let c=Key::pack(42,8,false);
    assert!(a<b && b<c && c<Key::pack(43,0,false));
    assert_eq!((b.key(),b.slot(),b.marker()),(42,7,true));
    assert!(Key::pack(u32::MAX as u64,(1<<31)-1,false)<Key::cut((u64::MAX,usize::MAX,false)));
    assert_eq!(std::mem::size_of::<Key>(),8);
}

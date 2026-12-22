// A specialization for the bounded driver. The accompanying Symbol is unchanged.
// Numeric order agrees with lexicographic (key, original slot, separator).
#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(transparent)]
pub(super) struct Key(u64);
impl Key {
    fn pack(key:u64, slot:usize, marker:bool)->Self {
        assert!(key <= u32::MAX as u64 && slot < (1usize<<31));
        Self((key<<32) | ((slot as u64)<<1) | u64::from(marker))
    }
    pub(super) fn key(self)->u64 { self.0>>32 }
    pub(super) fn slot(self)->usize { (self.0 as u32 >> 1) as usize }
    fn marker(self)->bool { self.0 & 1 != 0 }
}
impl std::fmt::Debug for Key {
    fn fmt(&self, f:&mut std::fmt::Formatter<'_>)->std::fmt::Result {
        std::fmt::Debug::fmt(&(self.key(),self.slot(),self.marker()),f)
    }
}

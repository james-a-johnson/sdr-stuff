use std::ffi::c_void;
use std::ptr::NonNull;

use num_complex::Complex32;

pub const COMPLEX_ZERO: Complex32 = Complex32::new(0.0, 0.0);

/// A Rust allocator that delegates to `volk_malloc` / `volk_free`.
///
/// Memory returned by this allocator is aligned to at least
/// `volk_get_alignment()` bytes (typically 32 or 64 bytes on AVX2/AVX-512
/// machines), which is the minimum alignment required by VOLK's `_a` (aligned)
/// SIMD kernels.
pub(crate) struct VolkAllocator;

unsafe impl std::alloc::Allocator for VolkAllocator {
    fn allocate(
        &self,
        layout: std::alloc::Layout,
    ) -> Result<NonNull<[u8]>, std::alloc::AllocError> {
        if layout.size() == 0 {
            return Err(std::alloc::AllocError);
        }
        let size = layout.size();
        let align = layout.align().max(volk_get_alignment());
        let ptr = volk_malloc(size, align);
        let ptr = NonNull::new(ptr as *mut u8).ok_or(std::alloc::AllocError)?;
        Ok(NonNull::slice_from_raw_parts(ptr, size))
    }

    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: std::alloc::Layout) {
        if layout.size() == 0 {
            return;
        }
        volk_free(ptr.as_ptr() as *mut c_void);
    }
}

/// A `Vec` backed by [`VolkAllocator`], used for all signal and tap buffers
/// that will be passed to VOLK kernels.
pub(crate) type VolkVec<T> = Vec<T, VolkAllocator>;

#[link(name = "volk")]
unsafe extern "C" {
    pub(crate) safe fn volk_malloc(size: usize, align: usize) -> *mut c_void;
    pub(crate) safe fn volk_free(ptr: *mut c_void);
    pub(crate) safe fn volk_get_alignment() -> usize;
    pub(crate) static volk_32fc_32f_dot_prod_32fc_u: unsafe extern "C" fn(
        out: *mut Complex32,
        input: *const Complex32,
        taps: *const f32,
        points: u32,
    );

    pub(crate) static volk_32fc_32fc_dot_prod_32fc_u: unsafe extern "C" fn(
        out: *mut Complex32,
        input: *const Complex32,
        taps: *const Complex32,
        points: u32,
    );

    pub(crate) static volk_32f_x2_dot_prod_32f_u: unsafe extern "C" fn(
        result: *mut f32,
        input: *const f32,
        taps: *const f32,
        num_points: u32,
    );

    pub(crate) static volk_32fc_s32fc_x2_rotator_32fc_u: unsafe extern "C" fn(
        result: *mut Complex32,
        input: *const Complex32,
        phase_inc: Complex32,
        phase: *mut Complex32,
        num_points: u32,
    );

    pub(crate) static volk_32fc_x2_multiply_conjugate_32fc_u: unsafe extern "C" fn(
        result: *mut Complex32,
        adata: *const Complex32,
        bdata: *const Complex32,
        num_points: u32,
    );

    pub(crate) static volk_16i_32fc_dot_prod_32fc_u: unsafe extern "C" fn(
        out: *mut Complex32,
        input: *const Complex32,
        taps: *const i16,
        num_points: u32,
    );

}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn alignment() {
        let mut complex = VolkVec::<Complex32>::with_capacity_in(16, VolkAllocator);
        complex.resize(16, Complex32::ZERO);
        let mut real = VolkVec::<f32>::with_capacity_in(16, VolkAllocator);
        real.resize(16, 0.0f32);
        let alignment = volk_get_alignment();

        assert_eq!(
            real.as_ptr() as usize % alignment,
            0,
            "Real signal not aligned properly"
        );
        assert_eq!(
            complex.as_ptr() as usize % alignment,
            0,
            "Complex signal not aligned properly"
        );
    }
}

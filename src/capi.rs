use crate::ebur128;

use smallvec::SmallVec;
use std::{ptr, slice};

// ABI compatible with ebur128_state
#[repr(C)]
pub struct State {
    mode: i32,
    channels: u32,
    samplerate: std::os::raw::c_ulong,
    internal: *mut ebur128::EbuR128,
}

impl From<ebur128::Error> for i32 {
    fn from(v: ebur128::Error) -> i32 {
        match v {
            ebur128::Error::NoMem => 1,
            ebur128::Error::InvalidMode => 2,
            ebur128::Error::InvalidChannelIndex => 3,
        }
    }
}

fn channel_from_i32(value: i32) -> Result<ebur128::Channel, ebur128::Error> {
    use ebur128::Channel;
    const {
        assert!(Channel::Unused as u32 == 0);
        assert!(Channel::Bm045 as u32 == 31);
    }
    match value {
        0 => Ok(Channel::Unused),
        1 => Ok(Channel::Left),
        2 => Ok(Channel::Right),
        3 => Ok(Channel::Center),
        4 => Ok(Channel::LeftSurround),
        5 => Ok(Channel::RightSurround),
        6 => Ok(Channel::DualMono),
        7 => Ok(Channel::MpSC),
        8 => Ok(Channel::MmSC),
        9 => Ok(Channel::Mp060),
        10 => Ok(Channel::Mm060),
        11 => Ok(Channel::Mp090),
        12 => Ok(Channel::Mm090),
        13 => Ok(Channel::Mp135),
        14 => Ok(Channel::Mm135),
        15 => Ok(Channel::Mp180),
        16 => Ok(Channel::Up000),
        17 => Ok(Channel::Up030),
        18 => Ok(Channel::Um030),
        19 => Ok(Channel::Up045),
        20 => Ok(Channel::Um045),
        21 => Ok(Channel::Up090),
        22 => Ok(Channel::Um090),
        23 => Ok(Channel::Up110),
        24 => Ok(Channel::Um110),
        25 => Ok(Channel::Up135),
        26 => Ok(Channel::Um135),
        27 => Ok(Channel::Up180),
        28 => Ok(Channel::Tp000),
        29 => Ok(Channel::Bp000),
        30 => Ok(Channel::Bp045),
        31 => Ok(Channel::Bm045),
        _ => Err(ebur128::Error::InvalidChannelIndex),
    }
}

/// # Safety
/// If non-null, `state` must point to a valid, initialized `State` whose `internal`
/// pointer (if non-null) points to a valid `EbuR128` instance not mutably aliased
/// for lifetime `'a`.
unsafe fn state_ref<'a>(state: *mut State) -> Option<&'a ebur128::EbuR128> {
    if state.is_null() {
        return None;
    }
    // SAFETY: Caller guarantees non-null `state` is valid for shared reads for `'a`.
    let s = unsafe { &*state };
    if s.internal.is_null() {
        return None;
    }
    // SAFETY: Caller guarantees non-null `s.internal` is valid for shared reads for `'a`.
    Some(unsafe { &*s.internal })
}

/// # Safety
/// If non-null, `state` must point to a valid, initialized, uniquely borrowed `State`
/// whose `internal` pointer (if non-null) points to a valid, uniquely borrowed `EbuR128`
/// instance for lifetime `'a`.
unsafe fn state_mut<'a>(state: *mut State) -> Option<(&'a mut State, &'a mut ebur128::EbuR128)> {
    if state.is_null() {
        return None;
    }
    // SAFETY: Caller guarantees non-null `state` is valid and uniquely accessible for `'a`.
    let s = unsafe { &mut *state };
    if s.internal.is_null() {
        return None;
    }
    // SAFETY: Caller guarantees non-null `s.internal` is valid and uniquely accessible for `'a`.
    let e = unsafe { &mut *s.internal };
    Some((s, e))
}

/// # Safety
/// When `samples > 0`, `src` must be valid for reading `samples` contiguous elements of `T`
/// for lifetime `'a`.
unsafe fn frames_slice<'a, T>(src: *const T, samples: usize) -> Option<&'a [T]> {
    if samples == 0 {
        return Some(&[]);
    }
    if src.is_null() {
        return None;
    }
    // SAFETY: `samples > 0`, `src` is non-null, and caller guarantees `src` is valid
    // for reading `samples` elements of `T` for `'a`.
    Some(unsafe { slice::from_raw_parts(src, samples) })
}

/// # Safety
/// When `size > 0`, `states` must point to `size` valid `*mut State` pointers, each
/// non-null entry pointing to a valid `State` with valid `internal` for `'a`.
unsafe fn collect_states<'a>(
    states: *mut *mut State,
    size: usize,
) -> Option<SmallVec<[&'a ebur128::EbuR128; 16]>> {
    if size == 0 {
        return Some(SmallVec::new());
    }
    if states.is_null() {
        return None;
    }
    // SAFETY: `size > 0`, `states` is non-null, and caller guarantees `size` readable pointers.
    let raw_states = unsafe { slice::from_raw_parts(states, size) };
    let mut refs = SmallVec::with_capacity(size);
    for &ptr in raw_states {
        // SAFETY: Caller guarantees each entry points to a valid `State` for `'a`.
        refs.push(unsafe { state_ref(ptr) }?);
    }
    Some(refs)
}

/// # Safety
/// If non-null, `out` must be valid for writing a single `f64`.
unsafe fn write_result(out: *mut f64, res: Result<f64, ebur128::Error>) -> i32 {
    if out.is_null() {
        return ebur128::Error::NoMem.into();
    }
    match res {
        Err(err) => err.into(),
        Ok(val) => {
            // SAFETY: `out` was verified non-null and caller guarantees it is writable.
            unsafe { *out = val };
            0
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ebur128_get_version(major: *mut i32, minor: *mut i32, patch: *mut i32) {
    // We're based on 1.2.6 so let's return that for now
    if !major.is_null() {
        // SAFETY: `major` is non-null and caller guarantees it is valid for writes.
        unsafe { *major = 1 };
    }
    if !minor.is_null() {
        // SAFETY: `minor` is non-null and caller guarantees it is valid for writes.
        unsafe { *minor = 2 };
    }
    if !patch.is_null() {
        // SAFETY: `patch` is non-null and caller guarantees it is valid for writes.
        unsafe { *patch = 6 };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ebur128_init(
    channels: u32,
    samplerate: std::os::raw::c_ulong,
    // Same values as our Mode enum
    mode: i32,
) -> *mut State {
    let Ok(rate) = u32::try_from(samplerate) else {
        return ptr::null_mut();
    };
    let Ok(mode_bits) = u8::try_from(mode) else {
        return ptr::null_mut();
    };

    let Ok(e) = ebur128::EbuR128::new(channels, rate, ebur128::Mode::from_bits_truncate(mode_bits))
    else {
        return ptr::null_mut();
    };

    let s = State {
        mode,
        channels,
        samplerate,
        internal: Box::into_raw(Box::new(e)),
    };

    Box::into_raw(Box::new(s))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ebur128_destroy(state: *mut *mut State) {
    if state.is_null() {
        return;
    }
    // SAFETY: `state` is non-null and caller guarantees it points to a readable/writable `*mut State`.
    let state_ptr = unsafe { *state };
    if state_ptr.is_null() {
        return;
    }

    // SAFETY: `state_ptr` was allocated via `Box::into_raw` in `ebur128_init` and is owned here.
    let s = unsafe { Box::from_raw(state_ptr) };
    if !s.internal.is_null() {
        // SAFETY: `s.internal` was allocated via `Box::into_raw` in `ebur128_init` and is owned here.
        let e = unsafe { Box::from_raw(s.internal) };
        drop(e);
    }
    drop(s);

    // SAFETY: `state` is non-null and valid for writes as guaranteed by caller.
    unsafe { *state = ptr::null_mut() };
}

// Same channel representation
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ebur128_set_channel(
    state: *mut State,
    channel_number: u32,
    value: i32,
) -> i32 {
    // SAFETY: Caller guarantees `state` is valid and uniquely accessible when non-null.
    let Some((_, e)) = (unsafe { state_mut(state) }) else {
        return ebur128::Error::NoMem.into();
    };

    let channel = match channel_from_i32(value) {
        Ok(channel) => channel,
        Err(err) => return err.into(),
    };

    match e.set_channel(channel_number, channel) {
        Err(err) => err.into(),
        Ok(()) => 0,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ebur128_change_parameters(
    state: *mut State,
    channels: u32,
    samplerate: std::os::raw::c_ulong,
) -> i32 {
    // SAFETY: Caller guarantees `state` is valid and uniquely accessible when non-null.
    let Some((s, e)) = (unsafe { state_mut(state) }) else {
        return ebur128::Error::NoMem.into();
    };

    if s.channels == channels && s.samplerate == samplerate {
        return 4; // EBUR128_ERROR_NO_CHANGE
    }

    let Ok(rate) = u32::try_from(samplerate) else {
        return ebur128::Error::NoMem.into();
    };

    match e.change_parameters(channels, rate) {
        Err(err) => err.into(),
        Ok(()) => {
            s.channels = channels;
            s.samplerate = samplerate;
            0
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ebur128_set_max_window(
    state: *mut State,
    window: std::os::raw::c_ulong,
) -> i32 {
    let Ok(window_u32) = u32::try_from(window) else {
        return ebur128::Error::NoMem.into();
    };
    let Ok(window_usize) = usize::try_from(window_u32) else {
        return ebur128::Error::NoMem.into();
    };

    // SAFETY: Caller guarantees `state` is valid and uniquely accessible when non-null.
    let Some((_, e)) = (unsafe { state_mut(state) }) else {
        return ebur128::Error::NoMem.into();
    };

    if e.max_window() == window_usize {
        return 4; // EBUR128_ERROR_NO_CHANGE
    }

    match e.set_max_window(window_u32) {
        Err(err) => err.into(),
        Ok(()) => 0,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ebur128_set_max_history(
    state: *mut State,
    history: std::os::raw::c_ulong,
) -> i32 {
    let Ok(history_u32) = u32::try_from(history) else {
        return ebur128::Error::NoMem.into();
    };
    let Ok(history_usize) = usize::try_from(history_u32) else {
        return ebur128::Error::NoMem.into();
    };

    // SAFETY: Caller guarantees `state` is valid and uniquely accessible when non-null.
    let Some((_, e)) = (unsafe { state_mut(state) }) else {
        return ebur128::Error::NoMem.into();
    };

    if e.max_history() == history_usize {
        return 4; // EBUR128_ERROR_NO_CHANGE
    }

    match e.set_max_history(history_u32) {
        Err(err) => err.into(),
        Ok(()) => 0,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ebur128_add_frames_short(
    state: *mut State,
    src: *const i16,
    frames: usize,
) -> i32 {
    // SAFETY: Caller guarantees `state` is valid and uniquely accessible when non-null.
    let Some((s, e)) = (unsafe { state_mut(state) }) else {
        return ebur128::Error::NoMem.into();
    };

    let Some(samples) = frames.checked_mul(s.channels as usize) else {
        return ebur128::Error::NoMem.into();
    };

    // SAFETY: Caller guarantees `src` is valid for reading `samples` `i16` values when `samples > 0`.
    let Some(buf) = (unsafe { frames_slice(src, samples) }) else {
        return ebur128::Error::NoMem.into();
    };

    match e.add_frames_i16(buf) {
        Err(err) => err.into(),
        Ok(()) => 0,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ebur128_add_frames_int(
    state: *mut State,
    src: *const i32,
    frames: usize,
) -> i32 {
    // SAFETY: Caller guarantees `state` is valid and uniquely accessible when non-null.
    let Some((s, e)) = (unsafe { state_mut(state) }) else {
        return ebur128::Error::NoMem.into();
    };

    let Some(samples) = frames.checked_mul(s.channels as usize) else {
        return ebur128::Error::NoMem.into();
    };

    // SAFETY: Caller guarantees `src` is valid for reading `samples` `i32` values when `samples > 0`.
    let Some(buf) = (unsafe { frames_slice(src, samples) }) else {
        return ebur128::Error::NoMem.into();
    };

    match e.add_frames_i32(buf) {
        Err(err) => err.into(),
        Ok(()) => 0,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ebur128_add_frames_float(
    state: *mut State,
    src: *const f32,
    frames: usize,
) -> i32 {
    // SAFETY: Caller guarantees `state` is valid and uniquely accessible when non-null.
    let Some((s, e)) = (unsafe { state_mut(state) }) else {
        return ebur128::Error::NoMem.into();
    };

    let Some(samples) = frames.checked_mul(s.channels as usize) else {
        return ebur128::Error::NoMem.into();
    };

    // SAFETY: Caller guarantees `src` is valid for reading `samples` `f32` values when `samples > 0`.
    let Some(buf) = (unsafe { frames_slice(src, samples) }) else {
        return ebur128::Error::NoMem.into();
    };

    match e.add_frames_f32(buf) {
        Err(err) => err.into(),
        Ok(()) => 0,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ebur128_add_frames_double(
    state: *mut State,
    src: *const f64,
    frames: usize,
) -> i32 {
    // SAFETY: Caller guarantees `state` is valid and uniquely accessible when non-null.
    let Some((s, e)) = (unsafe { state_mut(state) }) else {
        return ebur128::Error::NoMem.into();
    };

    let Some(samples) = frames.checked_mul(s.channels as usize) else {
        return ebur128::Error::NoMem.into();
    };

    // SAFETY: Caller guarantees `src` is valid for reading `samples` `f64` values when `samples > 0`.
    let Some(buf) = (unsafe { frames_slice(src, samples) }) else {
        return ebur128::Error::NoMem.into();
    };

    match e.add_frames_f64(buf) {
        Err(err) => err.into(),
        Ok(()) => 0,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ebur128_loudness_global(state: *mut State, out: *mut f64) -> i32 {
    // SAFETY: Caller guarantees `state` is valid for shared reads when non-null.
    let Some(e) = (unsafe { state_ref(state) }) else {
        return ebur128::Error::NoMem.into();
    };

    // SAFETY: Caller guarantees `out` is valid for writes when non-null.
    unsafe { write_result(out, e.loudness_global()) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ebur128_loudness_global_multiple(
    state: *mut *mut State,
    size: usize,
    out: *mut f64,
) -> i32 {
    // SAFETY: Caller guarantees `state` points to `size` valid `State` pointers when `size > 0`.
    let Some(refs) = (unsafe { collect_states(state, size) }) else {
        return ebur128::Error::NoMem.into();
    };

    // SAFETY: Caller guarantees `out` is valid for writes when non-null.
    unsafe {
        write_result(
            out,
            ebur128::EbuR128::loudness_global_multiple(refs.into_iter()),
        )
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ebur128_loudness_momentary(state: *mut State, out: *mut f64) -> i32 {
    // SAFETY: Caller guarantees `state` is valid for shared reads when non-null.
    let Some(e) = (unsafe { state_ref(state) }) else {
        return ebur128::Error::NoMem.into();
    };

    // SAFETY: Caller guarantees `out` is valid for writes when non-null.
    unsafe { write_result(out, e.loudness_momentary()) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ebur128_loudness_shortterm(state: *mut State, out: *mut f64) -> i32 {
    // SAFETY: Caller guarantees `state` is valid for shared reads when non-null.
    let Some(e) = (unsafe { state_ref(state) }) else {
        return ebur128::Error::NoMem.into();
    };

    // SAFETY: Caller guarantees `out` is valid for writes when non-null.
    unsafe { write_result(out, e.loudness_shortterm()) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ebur128_loudness_window(
    state: *mut State,
    window: std::os::raw::c_ulong,
    out: *mut f64,
) -> i32 {
    // SAFETY: Caller guarantees `state` is valid for shared reads when non-null.
    let Some(e) = (unsafe { state_ref(state) }) else {
        return ebur128::Error::NoMem.into();
    };

    let Ok(window) = u32::try_from(window) else {
        return ebur128::Error::NoMem.into();
    };

    // SAFETY: Caller guarantees `out` is valid for writes when non-null.
    unsafe { write_result(out, e.loudness_window(window)) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ebur128_loudness_range(state: *mut State, out: *mut f64) -> i32 {
    // SAFETY: Caller guarantees `state` is valid for shared reads when non-null.
    let Some(e) = (unsafe { state_ref(state) }) else {
        return ebur128::Error::NoMem.into();
    };

    // SAFETY: Caller guarantees `out` is valid for writes when non-null.
    unsafe { write_result(out, e.loudness_range()) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ebur128_loudness_range_multiple(
    state: *mut *mut State,
    size: usize,
    out: *mut f64,
) -> i32 {
    // SAFETY: Caller guarantees `state` points to `size` valid `State` pointers when `size > 0`.
    let Some(refs) = (unsafe { collect_states(state, size) }) else {
        return ebur128::Error::NoMem.into();
    };

    // SAFETY: Caller guarantees `out` is valid for writes when non-null.
    unsafe { write_result(out, ebur128::EbuR128::loudness_range_multiple(refs)) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ebur128_sample_peak(
    state: *mut State,
    channel_number: u32,
    out: *mut f64,
) -> i32 {
    // SAFETY: Caller guarantees `state` is valid for shared reads when non-null.
    let Some(e) = (unsafe { state_ref(state) }) else {
        return ebur128::Error::NoMem.into();
    };

    // SAFETY: Caller guarantees `out` is valid for writes when non-null.
    unsafe { write_result(out, e.sample_peak(channel_number)) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ebur128_prev_sample_peak(
    state: *mut State,
    channel_number: u32,
    out: *mut f64,
) -> i32 {
    // SAFETY: Caller guarantees `state` is valid for shared reads when non-null.
    let Some(e) = (unsafe { state_ref(state) }) else {
        return ebur128::Error::NoMem.into();
    };

    // SAFETY: Caller guarantees `out` is valid for writes when non-null.
    unsafe { write_result(out, e.prev_sample_peak(channel_number)) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ebur128_true_peak(
    state: *mut State,
    channel_number: u32,
    out: *mut f64,
) -> i32 {
    // SAFETY: Caller guarantees `state` is valid for shared reads when non-null.
    let Some(e) = (unsafe { state_ref(state) }) else {
        return ebur128::Error::NoMem.into();
    };

    // SAFETY: Caller guarantees `out` is valid for writes when non-null.
    unsafe { write_result(out, e.true_peak(channel_number)) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ebur128_prev_true_peak(
    state: *mut State,
    channel_number: u32,
    out: *mut f64,
) -> i32 {
    // SAFETY: Caller guarantees `state` is valid for shared reads when non-null.
    let Some(e) = (unsafe { state_ref(state) }) else {
        return ebur128::Error::NoMem.into();
    };

    // SAFETY: Caller guarantees `out` is valid for writes when non-null.
    unsafe { write_result(out, e.prev_true_peak(channel_number)) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ebur128_relative_threshold(state: *mut State, out: *mut f64) -> i32 {
    // SAFETY: Caller guarantees `state` is valid for shared reads when non-null.
    let Some(e) = (unsafe { state_ref(state) }) else {
        return ebur128::Error::NoMem.into();
    };

    // SAFETY: Caller guarantees `out` is valid for writes when non-null.
    unsafe { write_result(out, e.relative_threshold()) }
}

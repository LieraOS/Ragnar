// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-eye — FITS decoding via libcfitsio, loaded at runtime.
//
// Rewritten after empirical verification against the real library.
// The previous binding invented the ffgpv signature: firstelem is a
// scalar flat 1-based index, not a pointer to a coordinate array —
// passing a pointer made the library read the address as a huge pixel
// number and fail with status 308 "bad first element number".
// FITS cubes (naxis=3) are planar: plane p starts at p*w*h + 1.

use super::Decoded;
use libloading::Library;
use std::ffi::{c_char, c_int, c_long, c_void};

struct LibFits {
    open: unsafe extern "C" fn(*mut *mut c_void, *const c_char, c_int, *mut c_int) -> c_int,
    close: unsafe extern "C" fn(*mut c_void, *mut c_int) -> c_int,
    get_img_dim: unsafe extern "C" fn(*mut c_void, *mut c_int, *mut c_int) -> c_int,
    get_img_size: unsafe extern "C" fn(*mut c_void, c_int, *mut c_long, *mut c_int) -> c_int,
    // Correct signature: firstelem and nelem are scalars passed by value.
    read_pix: unsafe extern "C" fn(
        *mut c_void, c_int, c_long, c_long,
        *mut c_void, *mut c_void, *mut c_int, *mut c_int,
    ) -> c_int,
    _lib: Library,
}

fn lib() -> Result<&'static LibFits, String> {
    static L: std::sync::OnceLock<Result<LibFits, String>> = std::sync::OnceLock::new();
    L.get_or_init(|| unsafe {
        let lib = Library::new("libcfitsio.so.10")
            .or_else(|_| Library::new("libcfitsio.so"))
            .map_err(|e| e.to_string())?;
        Ok(LibFits {
            open: *lib.get(b"ffopen").map_err(|e| e.to_string())?,
            close: *lib.get(b"ffclos").map_err(|e| e.to_string())?,
            get_img_dim: *lib.get(b"ffgidm").map_err(|e| e.to_string())?,
            get_img_size: *lib.get(b"ffgisz").map_err(|e| e.to_string())?,
            read_pix: *lib.get(b"ffgpv").map_err(|e| e.to_string())?,
            _lib: lib,
        })
    })
    .as_ref()
    .map_err(|e| e.clone())
}

const READONLY: c_int = 0;
const TFLOAT: c_int = 42;

pub fn try_decode(path: &str) -> Result<Decoded, String> {
    let api = lib()?;
    let cpath = std::ffi::CString::new(path).map_err(|e| e.to_string())?;
    unsafe {
        let mut fptr: *mut c_void = std::ptr::null_mut();
        let mut status: c_int = 0;
        if (api.open)(&mut fptr, cpath.as_ptr(), READONLY, &mut status) != 0 || status != 0 {
            return Err(format!("ffopen status {status}"));
        }
        let result = decode_inner(api, fptr);
        let mut s2 = 0;
        (api.close)(fptr, &mut s2);
        result
    }
}

unsafe fn decode_inner(api: &LibFits, fptr: *mut c_void) -> Result<Decoded, String> {
    let mut status: c_int = 0;
    let mut naxis: c_int = 0;
    (api.get_img_dim)(fptr, &mut naxis, &mut status);
    if status != 0 || naxis < 2 {
        return Err("not a 2-D image".into());
    }
    let mut axes = [0 as c_long; 3];
    (api.get_img_size)(fptr, 3, axes.as_mut_ptr(), &mut status);
    let (w, h) = (axes[0] as u32, axes[1] as u32);
    if w == 0 || h == 0 || status != 0 {
        return Err("bad axes".into());
    }
    // Plane count: a cube with 3+ planes is treated as planar RGB;
    // anything else decodes as grayscale from the first plane.
    let planes = if naxis >= 3 { axes[2].max(1) } else { 1 };
    let color_planes = if planes >= 3 { 3 } else { 1 };
    let npix = (w * h) as usize;

    let mut channel_data: Vec<Vec<f32>> = Vec::new();
    for p in 0..color_planes as i64 {
        let mut pixels = vec![0f32; npix];
        let firstelem = p * npix as i64 + 1; // flat 1-based index, Fortran order
        let mut anynul: c_int = 0;
        status = 0;
        (api.read_pix)(
            fptr,
            TFLOAT,
            firstelem as c_long,
            npix as c_long,
            std::ptr::null_mut(), // null nulval → no null substitution
            pixels.as_mut_ptr() as *mut c_void,
            &mut anynul,
            &mut status,
        );
        if status != 0 {
            return Err(format!("ffgpv status {status}"));
        }
        channel_data.push(pixels);
    }

    // Float range is arbitrary in FITS — stretch min/max into 0..=255,
    // identical to how the other float formats (PFM, EXR fallback) render.
    let mut lo = f32::MAX;
    let mut hi = f32::MIN;
    for ch in &channel_data {
        for &v in ch.iter() {
            if v.is_finite() {
                lo = lo.min(v);
                hi = hi.max(v);
            }
        }
    }
    let span = (hi - lo).max(f32::EPSILON);
    let scale = |v: f32| -> u8 {
        if !v.is_finite() { return 0; }
        ((v - lo) / span * 255.0).round().clamp(0.0, 255.0) as u8
    };

    let mut rgba = Vec::with_capacity(npix * 4);
    // FITS convention: the first row in the data stream is the BOTTOM
    // row of the image (y increases upward in astronomy). Screen pixel
    // order is top-down, so rows are mirrored vertically here.
    let ws = w as usize;
    let mut order: Vec<usize> = Vec::with_capacity(npix);
    for row in 0..h as usize {
        let src_row = h as usize - 1 - row;
        order.extend((0..ws).map(|x| src_row * ws + x));
    }
    for &i in &order {
        if color_planes == 3 {
            rgba.push(scale(channel_data[0][i]));
            rgba.push(scale(channel_data[1][i]));
            rgba.push(scale(channel_data[2][i]));
        } else {
            let g = scale(channel_data[0][i]);
            rgba.extend_from_slice(&[g, g, g]);
        }
        rgba.push(255);
    }
    Ok(Decoded { width: w, height: h, rgba })
}

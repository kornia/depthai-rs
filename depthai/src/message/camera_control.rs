//! [`CameraControl`]: the message that sets a camera's focus and auto-exposure limits.

use std::ffi::c_int;

use depthai_sys as sys;

use crate::enums::{AutoFocusMode, Datatype};
use crate::error::{check, out_handle, Result};
use crate::message::{typed_from_raw, AnyMessage, Message, Sealed};

/// A `dai::CameraControl`, built on the host and either installed with
/// [`Camera::set_initial_control`](crate::node::Camera::set_initial_control)
/// before the pipeline starts, or sent into the camera's
/// [`input_control`](crate::node::Camera::input_control) through an
/// [`InputQueue`](crate::InputQueue).
///
/// Immutable once built, like every message: a clone shares the one underlying message and
/// `send` queues it for another thread, so there are no setters. Build it with one of the
/// constructors.
#[derive(Clone, Debug)]
pub struct CameraControl {
    any: AnyMessage,
}

impl Sealed for CameraControl {}
impl Message for CameraControl {
    const DATATYPE: Option<Datatype> = Some(Datatype::CameraControl);

    fn from_any(any: AnyMessage) -> Result<Self> {
        Ok(CameraControl { any })
    }

    fn as_any(&self) -> &AnyMessage {
        &self.any
    }
}

impl CameraControl {
    /// A new message with one setter applied.
    fn with(set: impl FnOnce(*mut sys::dai_msg) -> c_int) -> Result<Self> {
        let raw = out_handle(|out| unsafe { sys::dai_camera_control_new(out) })?;
        // SAFETY: a fresh owned handle from the shim.
        let control: Self = unsafe { typed_from_raw(raw) }?;
        // `control` is the only handle to this message until it is returned, so nothing
        // else can read it while the shim writes to it.
        check(set(control.any.raw().cast_mut()))?;
        Ok(control)
    }

    /// `CameraControl()` with `setManualFocus(lensPosition)`: `0..=255`; also turns autofocus off.
    /// On RVC4 it forces AF off and maps the lens position as `lens / 255`.
    pub fn manual_focus(lens_position: u8) -> Result<Self> {
        Self::with(|c| unsafe { sys::dai_camera_control_set_manual_focus(c, lens_position) })
    }

    /// `CameraControl()` with `setAutoFocusMode(mode)`. On RVC4 the two continuous modes
    /// collapse into one HAL mode.
    pub fn auto_focus(mode: AutoFocusMode) -> Result<Self> {
        Self::with(|c| unsafe { sys::dai_camera_control_set_auto_focus_mode(c, mode.to_raw()) })
    }

    /// `CameraControl()` with `setAutoExposureLimit(maxExposureTimeUs)`: cap AE exposure time.
    pub fn auto_exposure_limit(max_exposure_time_us: u32) -> Result<Self> {
        Self::with(|c| unsafe {
            sys::dai_camera_control_set_auto_exposure_limit(c, max_exposure_time_us)
        })
    }

    /// `CameraControl()` with `setAutoExposureMaxISO(aeMaxISO)`: cap AE sensitivity.
    pub fn auto_exposure_max_iso(max_iso: u32) -> Result<Self> {
        Self::with(|c| unsafe { sys::dai_camera_control_set_auto_exposure_max_iso(c, max_iso) })
    }
}

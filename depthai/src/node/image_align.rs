//! [`ImageAlign`]: `dai::node::ImageAlign`, a depth map (or image) reprojected onto another
//! camera's pixel grid.

use depthai_sys as sys;

use crate::enums::Backend;
use crate::error::{check, Result};
use crate::message::{AnyMessage, ImgFrame};
use crate::node::node_type;
use crate::port::{Input, Output};

node_type!(
    /// A `dai::node::ImageAlign`. Link the frame to move into [`input`](Self::input) and a
    /// frame of the target camera into [`input_align_to`](Self::input_align_to); read the
    /// result from [`output_aligned`](Self::output_aligned).
    ///
    /// The result carries the input's timestamp and sequence number. Its grid is the target's
    /// with the target's lens distortion taken out: a pixel of a distorted target frame and the
    /// same pixel of the aligned frame do not see the same ray.
    ImageAlign,
    dai_pipeline_create_image_align
);

impl ImageAlign {
    /// The frame to align (RAW16 depth: axial Z in mm; queue size 4, non-blocking).
    pub fn input(&self) -> Result<Input> {
        self.0.input_required("input")
    }

    /// A frame of the target camera: only its geometry is read (queue size 1, non-blocking).
    pub fn input_align_to(&self) -> Result<Input> {
        self.0.input_required("inputAlignTo")
    }

    /// The aligned frame. For RAW16 depth, axial Z in the target camera; 0 stays invalid.
    pub fn output_aligned(&self) -> Result<Output<ImgFrame>> {
        self.0.output_required("outputAligned")
    }

    /// The input frame the result was computed from.
    pub fn passthrough_input(&self) -> Result<Output<AnyMessage>> {
        self.0.output_required("passthroughInput")
    }

    /// `setOutputSize`: without it the result has the target frame's size.
    pub fn set_output_size(&self, width: i32, height: i32) -> Result<()> {
        check(unsafe { sys::dai_image_align_set_output_size(self.0.raw(), width, height) })
    }

    /// `setOutKeepAspectRatio`: with [`set_output_size`](Self::set_output_size), keep the
    /// target's aspect ratio (letterboxed) instead of stretching to the size.
    pub fn set_out_keep_aspect_ratio(&self, keep: bool) -> Result<()> {
        check(unsafe { sys::dai_image_align_set_out_keep_aspect_ratio(self.0.raw(), keep as i32) })
    }

    /// Output frames in flight (default 4). A consumer that holds results longer, such as a
    /// `Sync` waiting for a slower stream, needs more, or the node stalls.
    pub fn set_num_frames_pool(&self, n: i32) -> Result<()> {
        check(unsafe { sys::dai_image_align_set_num_frames_pool(self.0.raw(), n) })
    }

    /// The compute backend for RAW16 depth ([`Backend::Auto`] by default). Set before start.
    pub fn set_backend(&self, backend: Backend) -> Result<()> {
        check(unsafe { sys::dai_image_align_set_backend(self.0.raw(), backend.to_raw()) })
    }

    /// `setRunOnHost`: align on the host instead of the device. depthai-core's host path needs
    /// OpenCV; a depthai-core built without it (as this crate's default) throws at `run()`.
    pub fn set_run_on_host(&self, run_on_host: bool) -> Result<()> {
        check(unsafe { sys::dai_image_align_set_run_on_host(self.0.raw(), run_on_host as i32) })
    }
}

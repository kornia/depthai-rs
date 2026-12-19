//! [`VideoEncoder`]: `dai::node::VideoEncoder`, the on-device H.264/H.265/MJPEG
//! encoder.

use depthai_sys as sys;

use crate::enums::{RateControlMode, VideoEncoderProfile};
use crate::error::{check, Result};
use crate::message::{EncodedFrame, ImgFrame};
use crate::node::node_type;
use crate::port::{Input, Output};

node_type!(
    /// A `dai::node::VideoEncoder`. Feed it NV12 (or YUV420p) frames.
    VideoEncoder,
    dai_pipeline_create_video_encoder
);

impl VideoEncoder {
    /// The `in` port.
    pub fn input(&self) -> Result<Input> {
        self.0.input_required("in")
    }

    /// Encoded bytes as an [`ImgFrame`] of type `Bitstream` (Annex-B NAL units).
    pub fn bitstream(&self) -> Result<Output<ImgFrame>> {
        self.0.output_required("bitstream")
    }

    /// Encoded bytes as a typed [`EncodedFrame`] (frame type, profile, ...).
    pub fn out(&self) -> Result<Output<EncodedFrame>> {
        self.0.output_required("out")
    }

    pub fn set_default_profile_preset(&self, fps: f32, profile: VideoEncoderProfile) -> Result<()> {
        check(unsafe {
            sys::dai_video_encoder_set_default_profile_preset(self.0.raw(), fps, profile.to_raw())
        })
    }
    /// Keyframe every `freq` frames. Had no effect on RVC4 before depthai-core 3.9.
    pub fn set_keyframe_frequency(&self, freq: i32) -> Result<()> {
        check(unsafe { sys::dai_video_encoder_set_keyframe_frequency(self.0.raw(), freq) })
    }
    pub fn set_bitrate_kbps(&self, kbps: i32) -> Result<()> {
        check(unsafe { sys::dai_video_encoder_set_bitrate_kbps(self.0.raw(), kbps) })
    }
    pub fn set_bitrate(&self, bps: i32) -> Result<()> {
        check(unsafe { sys::dai_video_encoder_set_bitrate(self.0.raw(), bps) })
    }
    pub fn set_profile(&self, profile: VideoEncoderProfile) -> Result<()> {
        check(unsafe { sys::dai_video_encoder_set_profile(self.0.raw(), profile.to_raw()) })
    }
    /// On RVC4, VBR maps to VBR-CFR (using the max bitrate if set).
    pub fn set_rate_control_mode(&self, mode: RateControlMode) -> Result<()> {
        check(unsafe { sys::dai_video_encoder_set_rate_control_mode(self.0.raw(), mode.to_raw()) })
    }
    /// On RVC4 forwarded only when `> 0`.
    pub fn set_num_bframes(&self, n: i32) -> Result<()> {
        check(unsafe { sys::dai_video_encoder_set_num_bframes(self.0.raw(), n) })
    }
    /// MJPEG quality, 0..=100. On RVC4 only MJPEG uses it; H.264/H.265 use a fixed
    /// quantizer.
    pub fn set_quality(&self, quality: i32) -> Result<()> {
        check(unsafe { sys::dai_video_encoder_set_quality(self.0.raw(), quality) })
    }
    /// No effect on RVC4: it logs an error, yet frames still report `lossless = true`.
    pub fn set_lossless(&self, lossless: bool) -> Result<()> {
        check(unsafe { sys::dai_video_encoder_set_lossless(self.0.raw(), lossless as i32) })
    }
}

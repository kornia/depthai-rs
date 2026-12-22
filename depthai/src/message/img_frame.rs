//! [`ImgFrame`]: one image (or encoder bitstream chunk) from the device.

use std::time::Duration;

use depthai_sys as sys;

use crate::enums::{CameraBoardSocket, Datatype, ImgFrameType, LengthUnit};
use crate::error::{out_val, poll_val, Result};
use crate::message::{AnyMessage, Message, Sealed};

/// The image-specific metadata of an [`ImgFrame`] (timestamps, sequence number
/// and byte length are in the [`MessageHeader`](crate::MessageHeader)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImgFrameInfo {
    pub width: u32,
    pub height: u32,
    /// Row stride in bytes as depthai reports it. **May be 0** on some paths;
    /// treat 0 as "tightly packed" only after checking
    /// `data().len() >= width * height * bytes_per_pixel`.
    pub stride: u32,
    pub img_type: ImgFrameType,
    /// `getInstanceNum()`: for camera frames, the board socket the frame came from.
    pub instance_num: u32,
}

/// A `dai::ImgFrame`. Cloning shares the buffer; [`data`](Message::data) is
/// zero-copy and valid as long as any clone lives.
#[derive(Clone, Debug)]
pub struct ImgFrame {
    any: AnyMessage,
    info: ImgFrameInfo,
    exposure: Duration,
}

impl Sealed for ImgFrame {}
impl Message for ImgFrame {
    const DATATYPE: Option<Datatype> = Some(Datatype::ImgFrame);

    fn from_any(any: AnyMessage) -> Result<Self> {
        let raw: sys::dai_img_frame_info =
            out_val(|out| unsafe { sys::dai_img_frame_get_info(any.raw(), out) })?;
        let info = ImgFrameInfo {
            width: raw.width,
            height: raw.height,
            stride: raw.stride,
            img_type: ImgFrameType::from_raw(raw.type_),
            instance_num: raw.instance_num,
        };
        Ok(ImgFrame {
            any,
            info,
            exposure: Duration::from_micros(raw.exposure_us),
        })
    }

    fn as_any(&self) -> &AnyMessage {
        &self.any
    }
}

impl ImgFrame {
    pub fn info(&self) -> &ImgFrameInfo {
        &self.info
    }

    /// The pixel (or bitstream) bytes, zero-copy. Layout depends on
    /// [`img_type`](Self::img_type) and [`stride`](Self::stride). RVC4 pads the buffer past the
    /// last row, so it can be longer than the image.
    pub fn data(&self) -> &[u8] {
        self.any.data()
    }

    pub fn width(&self) -> u32 {
        self.info.width
    }

    /// `getExposureTime()`: how long the sensor exposed this frame. [`Duration::ZERO`] when
    /// the frame carries none. [`timestamp`](Message::timestamp) is the END of that exposure,
    /// so `timestamp - exposure / 2` is `getTimestamp(CameraExposureOffset::MIDDLE)`.
    pub fn exposure(&self) -> Duration {
        self.exposure
    }

    /// `getSensorTemperature()` in degrees Celsius; `None` when the frame carries no reading
    /// (RVC4: until the sensor's first read, and always for sensors without one; RVC2
    /// unverified).
    pub fn sensor_temperature(&self) -> Result<Option<f32>> {
        poll_val(|v| unsafe { sys::dai_img_frame_sensor_temperature(self.any.raw(), v) })
    }

    pub fn height(&self) -> u32 {
        self.info.height
    }

    /// Row stride in bytes as depthai reports it (may be 0 — see [`ImgFrameInfo::stride`]).
    pub fn stride(&self) -> u32 {
        self.info.stride
    }

    pub fn img_type(&self) -> ImgFrameType {
        self.info.img_type
    }

    pub fn instance_num(&self) -> u32 {
        self.info.instance_num
    }

    /// `getPlaneStride(plane)` for planar formats.
    pub fn plane_stride(&self, plane: i32) -> Result<u32> {
        out_val(|v| unsafe { sys::dai_img_frame_plane_stride(self.any.raw(), plane, v) })
    }

    /// `getPlaneHeight()` for planar formats.
    pub fn plane_height(&self) -> Result<u32> {
        out_val(|v| unsafe { sys::dai_img_frame_plane_height(self.any.raw(), v) })
    }

    /// `getTransformation().getIntrinsicMatrix()`: the pinhole of this frame's pixel grid, with
    /// every crop, scale and warp the device applied.
    pub fn intrinsics(&self) -> Result<[[f32; 3]; 3]> {
        // The shim writes row-major, which is how `[[f32; 3]; 3]` lies in memory.
        out_val(|k: &mut [[f32; 3]; 3]| unsafe {
            let out = k.as_flattened_mut().as_mut_ptr();
            sys::dai_img_frame_transformation_get_intrinsic_matrix(self.any.raw(), out)
        })
    }

    /// `getTransformation().getExtrinsics()`: the socket they lead to and `X_socket = T · X_frame`
    /// (row-major), with the turn of a rectified frame in it.
    ///
    /// `use_spec_translation` and `unit` as in
    /// [`CalibrationHandler::camera_extrinsics`](crate::CalibrationHandler::camera_extrinsics).
    pub fn extrinsics(
        &self,
        use_spec_translation: bool,
        unit: LengthUnit,
    ) -> Result<(CameraBoardSocket, [[f32; 4]; 4])> {
        let mut to = 0;
        // Row-major, as in `intrinsics`.
        let t = out_val(|t: &mut [[f32; 4]; 4]| unsafe {
            let out = t.as_flattened_mut().as_mut_ptr();
            sys::dai_img_frame_transformation_get_extrinsics(
                self.any.raw(),
                use_spec_translation as i32,
                unit.to_raw(),
                out,
                &mut to,
            )
        })?;
        Ok((CameraBoardSocket::from_raw(to), t))
    }
}

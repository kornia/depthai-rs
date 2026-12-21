//! Enumerations mirrored from depthai-core.
//!
//! Every enum carries an `Other(i32)` arm: values the device reports that this
//! crate does not name pass through instead of becoming errors, and raw
//! depthai values the crate does not name yet can still be passed in. The
//! numeric values are pinned against depthai-core by `static_assert`s in the C
//! shim.

use depthai_sys as sys;

macro_rules! dai_enum {
    (
        $(#[$meta:meta])*
        $name:ident { $( $(#[$vmeta:meta])* $variant:ident = $konst:ident ),* $(,)? }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name {
            $( $(#[$vmeta])* $variant, )*
            /// A value this crate does not name; carried through verbatim.
            Other(i32),
        }

        impl $name {
            /// The depthai-core numeric value.
            pub const fn to_raw(self) -> i32 {
                match self {
                    $( Self::$variant => sys::$konst, )*
                    Self::Other(v) => v,
                }
            }

            /// From the depthai-core numeric value (never fails).
            pub const fn from_raw(v: i32) -> Self {
                match v {
                    $( sys::$konst => Self::$variant, )*
                    other => Self::Other(other),
                }
            }
        }
    };
}

/// The shim's "negative selects the C++ default" convention for optional enums.
pub(crate) fn opt_raw<E: Into<i32>>(v: Option<E>) -> i32 {
    v.map_or(-1, Into::into)
}

macro_rules! into_i32 {
    ($($name:ident),*) => {$(
        impl From<$name> for i32 {
            fn from(v: $name) -> i32 {
                v.to_raw()
            }
        }
    )*};
}

dai_enum! {
    /// `dai::CameraBoardSocket`. On an OAK-D: `CamA` = colour, `CamB` = left mono,
    /// `CamC` = right mono.
    CameraBoardSocket {
        Auto = DAI_CAM_AUTO,
        CamA = DAI_CAM_A,
        CamB = DAI_CAM_B,
        CamC = DAI_CAM_C,
        CamD = DAI_CAM_D,
        CamE = DAI_CAM_E,
        CamF = DAI_CAM_F,
        CamG = DAI_CAM_G,
        CamH = DAI_CAM_H,
    }
}

dai_enum! {
    /// `dai::UsbSpeed`.
    UsbSpeed {
        Unknown = DAI_USB_UNKNOWN,
        Low = DAI_USB_LOW,
        Full = DAI_USB_FULL,
        /// USB 2.
        High = DAI_USB_HIGH,
        /// USB 3.
        Super = DAI_USB_SUPER,
        SuperPlus = DAI_USB_SUPER_PLUS,
    }
}

dai_enum! {
    /// `dai::ImgResizeMode`.
    ImgResizeMode {
        Crop = DAI_RESIZE_CROP,
        Stretch = DAI_RESIZE_STRETCH,
        Letterbox = DAI_RESIZE_LETTERBOX,
    }
}

dai_enum! {
    /// `dai::ImgFrame::Type` (the members this crate names; others pass through).
    ImgFrameType {
        Yuv420p = DAI_IMG_YUV420P,
        Rgb888p = DAI_IMG_RGB888P,
        Bgr888p = DAI_IMG_BGR888P,
        /// Interleaved RGB, 3 bytes per pixel.
        Rgb888i = DAI_IMG_RGB888I,
        Bgr888i = DAI_IMG_BGR888I,
        /// 16-bit raw / depth in millimetres.
        Raw16 = DAI_IMG_RAW16,
        Raw8 = DAI_IMG_RAW8,
        Nv12 = DAI_IMG_NV12,
        /// Encoder output (H.264/H.265/MJPEG bytes).
        Bitstream = DAI_IMG_BITSTREAM,
        /// 8-bit grayscale, 1 byte per pixel.
        Gray8 = DAI_IMG_GRAY8,
        None = DAI_IMG_NONE,
    }
}

dai_enum! {
    /// `dai::DatatypeEnum` (the members this crate names).
    Datatype {
        ADatatype = DAI_DT_ADATATYPE,
        Buffer = DAI_DT_BUFFER,
        ImgFrame = DAI_DT_IMG_FRAME,
        EncodedFrame = DAI_DT_ENCODED_FRAME,
        GateControl = DAI_DT_GATE_CONTROL,
        CameraControl = DAI_DT_CAMERA_CONTROL,
        NnData = DAI_DT_NN_DATA,
        ImgDetections = DAI_DT_IMG_DETECTIONS,
        ImuData = DAI_DT_IMU_DATA,
        MessageGroup = DAI_DT_MESSAGE_GROUP,
    }
}

dai_enum! {
    /// `dai::CameraModel` — the lens model a calibration was fitted with.
    CameraModel {
        Perspective = DAI_CAMERA_MODEL_PERSPECTIVE,
        Fisheye = DAI_CAMERA_MODEL_FISHEYE,
        Equirectangular = DAI_CAMERA_MODEL_EQUIRECTANGULAR,
        RadialDivision = DAI_CAMERA_MODEL_RADIAL_DIVISION,
    }
}

dai_enum! {
    /// `dai::LengthUnit` for extrinsic translations.
    LengthUnit {
        Meter = DAI_LENGTH_METER,
        Centimeter = DAI_LENGTH_CENTIMETER,
        Millimeter = DAI_LENGTH_MILLIMETER,
        Inch = DAI_LENGTH_INCH,
        Foot = DAI_LENGTH_FOOT,
        Custom = DAI_LENGTH_CUSTOM,
    }
}

dai_enum! {
    /// `dai::IMUSensor` (the members this crate names).
    ImuSensor {
        AccelerometerRaw = DAI_IMU_ACCELEROMETER_RAW,
        AccelerometerCalibrated = DAI_IMU_ACCELEROMETER_CALIBRATED,
        GyroscopeRaw = DAI_IMU_GYROSCOPE_RAW,
        MagnetometerRaw = DAI_IMU_MAGNETOMETER_RAW,
        RotationVector = DAI_IMU_ROTATION_VECTOR,
    }
}

dai_enum! {
    /// `dai::IMUReport::Accuracy`.
    ImuAccuracy {
        Unreliable = DAI_IMU_ACCURACY_UNRELIABLE,
        Low = DAI_IMU_ACCURACY_LOW,
        Medium = DAI_IMU_ACCURACY_MEDIUM,
        High = DAI_IMU_ACCURACY_HIGH,
    }
}

dai_enum! {
    /// `dai::VideoEncoderProperties::Profile`.
    VideoEncoderProfile {
        H264Baseline = DAI_VENC_H264_BASELINE,
        H264High = DAI_VENC_H264_HIGH,
        H264Main = DAI_VENC_H264_MAIN,
        H265Main = DAI_VENC_H265_MAIN,
        Mjpeg = DAI_VENC_MJPEG,
    }
}

dai_enum! {
    /// `dai::VideoEncoderProperties::RateControlMode`.
    RateControlMode {
        Cbr = DAI_VENC_RC_CBR,
        Vbr = DAI_VENC_RC_VBR,
    }
}

dai_enum! {
    /// `dai::node::StereoDepth::PresetMode`.
    StereoPresetMode {
        FastAccuracy = DAI_STEREO_PRESET_FAST_ACCURACY,
        FastDensity = DAI_STEREO_PRESET_FAST_DENSITY,
        Default = DAI_STEREO_PRESET_DEFAULT,
        Face = DAI_STEREO_PRESET_FACE,
        HighDetail = DAI_STEREO_PRESET_HIGH_DETAIL,
        Robotics = DAI_STEREO_PRESET_ROBOTICS,
        Density = DAI_STEREO_PRESET_DENSITY,
        Accuracy = DAI_STEREO_PRESET_ACCURACY,
    }
}

dai_enum! {
    /// `XLinkDeviceState_t` — what state an enumerated device is in.
    DeviceState {
        Any = DAI_XLINK_STATE_ANY,
        Booted = DAI_XLINK_STATE_BOOTED,
        Unbooted = DAI_XLINK_STATE_UNBOOTED,
        /// Sitting in the bootloader (a PoE device wedged here needs a
        /// [`DeviceBootloader`](crate::DeviceBootloader) open+drop to reboot).
        Bootloader = DAI_XLINK_STATE_BOOTLOADER,
        FlashBooted = DAI_XLINK_STATE_FLASH_BOOTED,
    }
}

dai_enum! {
    /// `XLinkProtocol_t` — how an enumerated device is reachable.
    XLinkProtocol {
        UsbVsc = DAI_XLINK_PROTOCOL_USB_VSC,
        UsbCdc = DAI_XLINK_PROTOCOL_USB_CDC,
        Pcie = DAI_XLINK_PROTOCOL_PCIE,
        Ipc = DAI_XLINK_PROTOCOL_IPC,
        TcpIp = DAI_XLINK_PROTOCOL_TCP_IP,
        LocalShdmem = DAI_XLINK_PROTOCOL_LOCAL_SHDMEM,
        TcpIpOrLocalShdmem = DAI_XLINK_PROTOCOL_TCP_IP_OR_LOCAL_SHDMEM,
        UsbEp = DAI_XLINK_PROTOCOL_USB_EP,
        Any = DAI_XLINK_PROTOCOL_ANY,
    }
}

dai_enum! {
    /// `XLinkPlatform_t` — the silicon of an enumerated device.
    XLinkPlatform {
        Any = DAI_XLINK_PLATFORM_ANY,
        Myriad2 = DAI_XLINK_PLATFORM_MYRIAD_2,
        MyriadX = DAI_XLINK_PLATFORM_MYRIAD_X,
        Rvc3 = DAI_XLINK_PLATFORM_RVC3,
        Rvc4 = DAI_XLINK_PLATFORM_RVC4,
    }
}

dai_enum! {
    /// `dai::EncodedFrame::Profile`.
    EncodedFrameProfile {
        Jpeg = DAI_ENC_PROFILE_JPEG,
        /// H.264.
        Avc = DAI_ENC_PROFILE_AVC,
        /// H.265.
        Hevc = DAI_ENC_PROFILE_HEVC,
    }
}

dai_enum! {
    /// `dai::EncodedFrame::FrameType`.
    EncodedFrameType {
        /// Keyframe.
        I = DAI_ENC_FRAME_I,
        P = DAI_ENC_FRAME_P,
        B = DAI_ENC_FRAME_B,
        Unknown = DAI_ENC_FRAME_UNKNOWN,
    }
}

dai_enum! {
    /// `dai::CameraControl::AutoFocusMode`.
    AutoFocusMode {
        /// Autofocus off: the lens stays where the last manual focus put it.
        Off = DAI_AF_OFF,
        /// Focus once per trigger, then hold.
        Auto = DAI_AF_AUTO,
        Macro = DAI_AF_MACRO,
        /// Continuous, smooth: for video.
        ContinuousVideo = DAI_AF_CONTINUOUS_VIDEO,
        /// Continuous, fast: for stills.
        ContinuousPicture = DAI_AF_CONTINUOUS_PICTURE,
        /// Extended depth of field (no lens movement).
        Edof = DAI_AF_EDOF,
    }
}

dai_enum! {
    /// `dai::Platform`.
    Platform {
        Rvc2 = DAI_PLATFORM_RVC2,
        Rvc3 = DAI_PLATFORM_RVC3,
        Rvc4 = DAI_PLATFORM_RVC4,
    }
}

dai_enum! {
    /// `dai::ExternalFrameSyncRole`: drive, follow or ignore the FSYNC pin.
    ExternalFrameSyncRole {
        /// Device picks `Master`/`Slave`, or `Isolated` when the pin is unusable.
        AutoDetect = DAI_EXT_FSYNC_AUTO_DETECT,
        Master = DAI_EXT_FSYNC_MASTER,
        Slave = DAI_EXT_FSYNC_SLAVE,
        /// On-board frame sync only; the FSYNC pin is left free.
        Isolated = DAI_EXT_FSYNC_ISOLATED,
    }
}

dai_enum! {
    /// `dai::Backend`: where a processing node (ImageAlign) computes.
    Backend {
        Cpu = DAI_BACKEND_CPU,
        Hw = DAI_BACKEND_HW,
        Gpu = DAI_BACKEND_GPU,
        /// The node's own choice; the default.
        Auto = DAI_BACKEND_AUTO,
    }
}

into_i32!(
    CameraBoardSocket,
    UsbSpeed,
    ImgResizeMode,
    ImgFrameType,
    Datatype,
    CameraModel,
    LengthUnit,
    ImuSensor,
    ImuAccuracy,
    VideoEncoderProfile,
    RateControlMode,
    StereoPresetMode,
    DeviceState,
    XLinkProtocol,
    XLinkPlatform,
    EncodedFrameProfile,
    EncodedFrameType,
    AutoFocusMode,
    Platform,
    ExternalFrameSyncRole,
    Backend
);

dai_enum! {
    /// `dai::TensorInfo::DataType`: how one tensor element is stored.
    TensorDataType {
        Fp16 = DAI_TENSOR_FP16,
        /// Unsigned 8-bit, quantised (`(v - qp_zp) * qp_scale`).
        U8f = DAI_TENSOR_U8F,
        /// Signed 32-bit integer.
        Int = DAI_TENSOR_INT,
        Fp32 = DAI_TENSOR_FP32,
        /// Signed 8-bit, quantised.
        I8 = DAI_TENSOR_I8,
        Fp64 = DAI_TENSOR_FP64,
        /// Unsigned 16-bit, quantised.
        U16f = DAI_TENSOR_U16F,
    }
}

dai_enum! {
    /// `dai::TensorInfo::StorageOrder`: the meaning of a tensor's dims, outermost
    /// first (the values spell the axes, e.g. `0x4321` = N,C,H,W).
    StorageOrder {
        Nhwc = DAI_ORDER_NHWC,
        Nhcw = DAI_ORDER_NHCW,
        Nchw = DAI_ORDER_NCHW,
        Hwc = DAI_ORDER_HWC,
        Chw = DAI_ORDER_CHW,
        Nc = DAI_ORDER_NC,
        C = DAI_ORDER_C,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_passes_unknown_through() {
        assert_eq!(CameraBoardSocket::from_raw(1), CameraBoardSocket::CamB);
        assert_eq!(CameraBoardSocket::CamB.to_raw(), 1);
        assert_eq!(CameraBoardSocket::from_raw(-1), CameraBoardSocket::Auto);
        assert_eq!(
            CameraBoardSocket::from_raw(42),
            CameraBoardSocket::Other(42)
        );
        assert_eq!(CameraBoardSocket::Other(42).to_raw(), 42);
        assert_eq!(ImgFrameType::from_raw(30), ImgFrameType::Gray8);
        assert_eq!(Datatype::from_raw(28), Datatype::MessageGroup);
        assert_eq!(Datatype::from_raw(8), Datatype::CameraControl);
        assert_eq!(AutoFocusMode::from_raw(0), AutoFocusMode::Off);
        assert_eq!(AutoFocusMode::ContinuousVideo.to_raw(), 3);
        assert_eq!(AutoFocusMode::Edof.to_raw(), 5);
        assert_eq!(ImuSensor::GyroscopeRaw.to_raw(), 0x15);
        assert_eq!(DeviceState::from_raw(3), DeviceState::Bootloader);
        assert_eq!(XLinkPlatform::from_raw(2480), XLinkPlatform::MyriadX);
        assert_eq!(EncodedFrameType::from_raw(0), EncodedFrameType::I);
        assert_eq!(opt_raw::<UsbSpeed>(None), -1);
        assert_eq!(opt_raw(Some(UsbSpeed::High)), 3);
        assert_eq!(
            ExternalFrameSyncRole::from_raw(-1),
            ExternalFrameSyncRole::AutoDetect
        );
        assert_eq!(ExternalFrameSyncRole::Master.to_raw(), 0);
        assert_eq!(ExternalFrameSyncRole::Slave.to_raw(), 1);
        assert_eq!(ExternalFrameSyncRole::Isolated.to_raw(), 2);
        assert_eq!(Backend::Cpu.to_raw(), 0);
        assert_eq!(Backend::from_raw(2), Backend::Gpu);
        assert_eq!(Backend::Auto.to_raw(), 3);
    }
}

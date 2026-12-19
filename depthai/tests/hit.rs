//! Hardware integration tests: need an OAK attached and `DEPTHAI_HIT=1`.
//!
//! `DEPTHAI_HIT=1 cargo test -p depthai --test hit -- --ignored --test-threads=1`

use std::time::{Duration, Instant};

use depthai::node::{Camera, Imu, Node, StereoDepth, Sync, VideoEncoder};
use depthai::{
    CameraBoardSocket, Device, ImgFrame, ImgFrameType, ImgResizeMode, ImuSensor, LengthUnit,
    Message, OutputQueue, Pipeline,
};

fn gate() -> bool {
    if std::env::var_os("DEPTHAI_HIT").is_none() {
        eprintln!("DEPTHAI_HIT not set; skipping");
        return false;
    }
    true
}

#[test]
#[ignore]
fn lists_and_opens_a_device() {
    if !gate() {
        return;
    }
    let all = Device::all_available().unwrap();
    assert!(!all.is_empty(), "no OAK found");
    let dev = Device::open(None, None).unwrap();
    assert!(!dev.id().unwrap().is_empty());
    assert!(!dev.connected_cameras().unwrap().is_empty());
    let calib = dev.read_calibration().unwrap();
    let k = calib
        .camera_intrinsics(CameraBoardSocket::CamA, None)
        .unwrap();
    assert_eq!(k[2][2], 1.0);
    let t = calib
        .camera_extrinsics(
            CameraBoardSocket::CamB,
            CameraBoardSocket::CamC,
            false,
            LengthUnit::Meter,
        )
        .unwrap();
    let baseline = (t[0][3].powi(2) + t[1][3].powi(2) + t[2][3].powi(2)).sqrt();
    assert!(
        baseline > 0.01 && baseline < 0.5,
        "baseline {baseline} m looks wrong"
    );
}

#[test]
#[ignore]
fn stereo_sync_delivers_synced_pairs() {
    if !gate() {
        return;
    }
    let dev = Device::open(None, None).unwrap();
    let pipeline = Pipeline::new(&dev).unwrap();
    let left = pipeline.create::<Camera>().unwrap();
    left.build(CameraBoardSocket::CamB).unwrap();
    let right = pipeline.create::<Camera>().unwrap();
    right.build(CameraBoardSocket::CamC).unwrap();
    let gray_output = |cam: &Camera| {
        cam.request_output(
            (640, 400),
            Some(ImgFrameType::Gray8),
            ImgResizeMode::Crop,
            Some(30.0),
            Some(false),
        )
        .unwrap()
    };
    let lo = gray_output(&left);
    let ro = gray_output(&right);
    let sync = pipeline.create::<Sync>().unwrap();
    sync.set_sync_threshold(Duration::from_millis(16)).unwrap();
    lo.link(&sync.input("left").unwrap()).unwrap();
    ro.link(&sync.input("right").unwrap()).unwrap();
    let q = sync.out().unwrap().create_output_queue(4, false).unwrap();
    pipeline.start().unwrap();

    let mut got = 0;
    let mut retained: Option<ImgFrame> = None;
    for _ in 0..40 {
        let Some(g) = q.get(Duration::from_secs(2)).unwrap() else {
            continue;
        };
        let l: ImgFrame = g.get("left").unwrap().unwrap();
        let r: ImgFrame = g.get("right").unwrap().unwrap();
        assert_eq!(l.img_type(), ImgFrameType::Gray8);
        assert_eq!(l.data().len(), 640 * 400);
        assert_eq!(r.data().len(), 640 * 400);
        assert!(g.is_synced(Duration::from_millis(16)).unwrap());
        let now = depthai::steady_now().unwrap();
        assert!(l.timestamp() <= now, "frame timestamp in the future");
        // A camera's own output carries the exposure it was taken with; under a frame period.
        for eye in [&l, &r] {
            let e = eye.exposure();
            assert!(
                e > Duration::ZERO && e < Duration::from_millis(34),
                "exposure {e:?}"
            );
        }
        if retained.is_none() {
            retained = Some(l.clone());
        }
        got += 1;
        if got >= 10 {
            break;
        }
    }
    assert!(got >= 10, "only {got} pairs");
    // A retained frame stays readable after many later polls.
    let r = retained.unwrap();
    assert_eq!(r.data().len(), 640 * 400);
    pipeline.stop().unwrap();
}

#[test]
#[ignore]
fn imu_streams_nonzero_timestamps() {
    if !gate() {
        return;
    }
    let dev = Device::open(None, None).unwrap();
    let name = dev.connected_imu().unwrap();
    if name.is_empty() || name == "NONE" {
        eprintln!("no IMU on this board; skipping");
        return;
    }
    let pipeline = Pipeline::new(&dev).unwrap();
    let imu = pipeline.create::<Imu>().unwrap();
    imu.enable_sensor(ImuSensor::AccelerometerRaw, 100).unwrap();
    imu.enable_sensor(ImuSensor::GyroscopeRaw, 100).unwrap();
    imu.set_batch_report_threshold(5).unwrap();
    imu.set_max_batch_reports(5).unwrap();
    let q = imu.out().unwrap().create_output_queue(50, false).unwrap();
    pipeline.start().unwrap();
    let mut samples = 0;
    for _ in 0..50 {
        let Some(b) = q.get(Duration::from_millis(500)).unwrap() else {
            continue;
        };
        for p in b.packets().unwrap() {
            if !p.accelerometer.timestamp.is_zero() && !p.gyroscope.timestamp.is_zero() {
                samples += 1;
            }
        }
        if samples > 50 {
            break;
        }
    }
    assert!(samples > 50, "only {samples} IMU samples");
    pipeline.stop().unwrap();
}

/// Device nodes cannot be created on a host-only pipeline, so the fixed port
/// names the wrappers assume are pinned here, against a real device.
#[test]
#[ignore]
fn device_node_port_names_are_what_the_wrappers_assume() {
    if !gate() {
        return;
    }
    let dev = Device::open(None, None).unwrap();
    let p = Pipeline::new(&dev).unwrap();
    let enc = p.create::<VideoEncoder>().unwrap();
    enc.input().unwrap();
    enc.bitstream().unwrap();
    enc.out().unwrap();
    let sd = p.create::<StereoDepth>().unwrap();
    for name in ["left", "right", "inputAlignTo"] {
        assert!(
            sd.input_by_name(name).unwrap().is_some(),
            "StereoDepth input {name}"
        );
    }
    for name in [
        "depth",
        "disparity",
        "rectifiedLeft",
        "rectifiedRight",
        "syncedLeft",
        "syncedRight",
        "confidenceMap",
    ] {
        assert!(
            sd.output_by_name(name).unwrap().is_some(),
            "StereoDepth output {name}"
        );
    }
    let imu = p.create::<Imu>().unwrap();
    imu.out().unwrap();
    assert_eq!(imu.type_name().unwrap(), "IMU");

    // Node::Output* handed out earlier must still be valid after more requests.
    let cam = p.create::<Camera>().unwrap();
    cam.build(CameraBoardSocket::CamA).unwrap();
    let first = cam
        .request_output((640, 400), None, ImgResizeMode::Crop, None, None)
        .unwrap();
    let name0 = first.name().unwrap();
    for _ in 0..3 {
        cam.request_output((320, 200), None, ImgResizeMode::Crop, None, None)
            .unwrap();
    }
    assert_eq!(first.name().unwrap(), name0);
}

/// The Gate valve: closed → no frames reach the host; open → frames flow again.
#[test]
#[ignore]
fn gate_closes_and_opens_a_stream() {
    if !gate() {
        return;
    }
    use depthai::node::Gate;
    use depthai::GateControl;
    let dev = Device::open(None, None).unwrap();
    let pipeline = Pipeline::new(&dev).unwrap();
    let cam = pipeline.create::<Camera>().unwrap();
    cam.build(CameraBoardSocket::CamA).unwrap();
    let out = cam
        .request_output(
            (320, 240),
            Some(ImgFrameType::Nv12),
            ImgResizeMode::Crop,
            Some(30.0),
            None,
        )
        .unwrap();
    let g = pipeline.create::<Gate>().unwrap();
    out.link(&g.input().unwrap()).unwrap();
    let q = g
        .output()
        .unwrap()
        .cast::<ImgFrame>()
        .create_output_queue(4, false)
        .unwrap();
    let ctl = g
        .input_control()
        .unwrap()
        .create_input_queue(4, false)
        .unwrap();
    pipeline.start().unwrap();
    assert!(
        q.get(Duration::from_secs(3)).unwrap().is_some(),
        "open gate delivers"
    );
    ctl.send(&GateControl::close().unwrap()).unwrap();
    std::thread::sleep(Duration::from_millis(500)); // in-flight frames land
    while q.try_get().unwrap().is_some() {}
    assert!(
        q.get(Duration::from_secs(1)).unwrap().is_none(),
        "closed gate delivers nothing"
    );
    ctl.send(&GateControl::open().unwrap()).unwrap();
    assert!(
        q.get(Duration::from_secs(3)).unwrap().is_some(),
        "reopened gate delivers"
    );
    pipeline.stop().unwrap();
}

/// DetectionNetwork on an RVC2: the zoo YOLO model builds, runs, and produces
/// an ImgDetections (first run downloads the archive; needs internet).
#[test]
#[ignore]
fn detection_network_runs_zoo_yolo() {
    if !gate() {
        return;
    }
    use depthai::node::DetectionNetwork;
    use depthai::NNModelDescription;
    let dev = Device::open(None, None).unwrap();
    let pipeline = Pipeline::new(&dev).unwrap();
    let cam = pipeline.create::<Camera>().unwrap();
    cam.build(CameraBoardSocket::CamA).unwrap();
    let det = pipeline.create::<DetectionNetwork>().unwrap();
    det.build_camera(
        &cam,
        &NNModelDescription::new("luxonis/yolov6-nano:r2-coco-512x288"),
        Some(10.0),
        None,
    )
    .unwrap();
    assert_eq!(
        det.classes().unwrap().len(),
        80,
        "COCO class list from the archive"
    );
    let q = det.out().unwrap().create_output_queue(4, false).unwrap();
    let raw = det
        .out_network()
        .unwrap()
        .create_output_queue(4, false)
        .unwrap();
    pipeline.start().unwrap();
    let dets = q
        .get(Duration::from_secs(15))
        .unwrap()
        .expect("an ImgDetections within 15 s");
    let _ = dets.detections().unwrap(); // may be empty; must decode
    let nn = raw
        .get(Duration::from_secs(5))
        .unwrap()
        .expect("NNData on outNetwork");
    let tensors = nn.tensors().unwrap();
    assert!(!tensors.is_empty(), "YOLO reports its output layers");
    for t in &tensors {
        let n = nn.tensor_f32(t, true).unwrap().len();
        assert_eq!(n, t.num_elements(), "{}: dims {:?}", t.name, t.dims);
    }
    pipeline.stop().unwrap();
}

/// CameraControl: a fixed focus installed as `initialControl`, then changed at runtime
/// through `inputControl`; frames keep flowing through both.
#[test]
#[ignore]
fn camera_control_sets_a_fixed_focus() {
    if !gate() {
        return;
    }
    use depthai::{AutoFocusMode, CameraControl};
    let dev = Device::open(None, None).unwrap();
    let pipeline = Pipeline::new(&dev).unwrap();
    let cam = pipeline.create::<Camera>().unwrap();
    cam.build(CameraBoardSocket::CamA).unwrap();
    let initial = CameraControl::manual_focus(130).unwrap();
    cam.set_initial_control(&initial).unwrap();
    let q = cam
        .request_output(
            (320, 240),
            Some(ImgFrameType::Nv12),
            ImgResizeMode::Crop,
            Some(30.0),
            None,
        )
        .unwrap()
        .create_output_queue(4, false)
        .unwrap();
    let ctl = cam
        .input_control()
        .unwrap()
        .create_input_queue(4, false)
        .unwrap();
    pipeline.start().unwrap();
    assert!(
        q.get(Duration::from_secs(3)).unwrap().is_some(),
        "frames flow with the initial focus"
    );
    ctl.send(&CameraControl::manual_focus(90).unwrap()).unwrap();
    ctl.send(&CameraControl::auto_focus(AutoFocusMode::Off).unwrap())
        .unwrap();
    assert!(
        q.get(Duration::from_secs(3)).unwrap().is_some(),
        "frames keep flowing after a runtime control"
    );
}

// ---- platform-gated checks (RVC2 vs RVC4) ----
//
// `Pipeline::stop` closes the device, so every pipeline below gets a fresh `Device`.

use depthai::node::{DetectionNetwork, NeuralNetwork};
use depthai::{
    CameraControl, ExternalFrameSyncRole, ImuSensor as Imus, NNArchive, NNModelDescription,
    Platform, UsbSpeed, VideoEncoderProfile,
};

/// Open the first device, retrying while an RVC2 reboots after the previous close.
fn open_dev() -> Device {
    open_dev_at(None)
}

fn open_dev_at(max_usb_speed: Option<UsbSpeed>) -> Device {
    let mut last = None;
    for _ in 0..10 {
        match Device::open(None, max_usb_speed) {
            Ok(d) => return d,
            Err(e) => last = Some(e),
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    panic!("no device after 10 s: {last:?}");
}

fn rvc4(dev: &Device) -> bool {
    dev.platform().unwrap() == Platform::Rvc4
}

/// Probe the platform on a device that is closed again before returning.
fn probe_rvc4() -> bool {
    rvc4(&open_dev())
}

/// Start a one-camera pipeline on a fresh device and return the first frame of `request_output`.
fn first_frame(ty: ImgFrameType) -> depthai::Result<Option<ImgFrame>> {
    let dev = open_dev();
    let pipeline = Pipeline::new(&dev)?;
    let cam = pipeline.create::<Camera>()?;
    cam.build(CameraBoardSocket::CamA)?;
    let q = cam
        .request_output((640, 360), Some(ty), ImgResizeMode::Crop, Some(15.0), None)?
        .create_output_queue(4, false)?;
    pipeline.start()?;
    let f = q.get(Duration::from_secs(5));
    let _ = pipeline.stop();
    f
}

/// First disparity frame of a stereo pair on a fresh device.
fn disparity_frame(subpixel: bool) -> ImgFrame {
    let dev = open_dev();
    let pipeline = Pipeline::new(&dev).unwrap();
    let cams: Vec<Camera> = [CameraBoardSocket::CamB, CameraBoardSocket::CamC]
        .into_iter()
        .map(|s| {
            let c = pipeline.create::<Camera>().unwrap();
            c.build(s).unwrap();
            c
        })
        .collect();
    let sd = pipeline.create::<StereoDepth>().unwrap();
    sd.set_subpixel(subpixel).unwrap();
    sd.set_left_right_check(true).unwrap();
    for (c, port) in cams.iter().zip([sd.left().unwrap(), sd.right().unwrap()]) {
        c.request_output((640, 400), None, ImgResizeMode::Crop, Some(15.0), None)
            .unwrap()
            .link(&port)
            .unwrap();
    }
    let q = sd
        .disparity()
        .unwrap()
        .create_output_queue(4, false)
        .unwrap();
    pipeline.start().unwrap();
    let f = q.get(Duration::from_secs(10)).unwrap().expect("disparity");
    pipeline.stop().unwrap();
    f
}

fn bytes_per_px(f: &ImgFrame) -> usize {
    f.data().len() / (f.width() * f.height()) as usize
}

#[test]
#[ignore]
fn stereo_set_output_size_follows_platform() {
    if !gate() {
        return;
    }
    let dev = open_dev();
    let p = Pipeline::new(&dev).unwrap();
    let sd = p.create::<StereoDepth>().unwrap();
    let r = sd.set_output_size(320, 200);
    if rvc4(&dev) {
        assert!(r.is_err(), "RVC4 must reject setOutputSize");
    } else {
        r.unwrap();
    }
}

#[test]
#[ignore]
fn stereo_subpixel_ab() {
    if !gate() {
        return;
    }
    let is4 = probe_rvc4();
    let on = disparity_frame(true);
    let no_sub = disparity_frame(false);
    eprintln!(
        "bytes/px: on {}, no-subpixel {}",
        bytes_per_px(&on),
        bytes_per_px(&no_sub)
    );
    if is4 {
        // subpixel always on.
        assert_eq!(bytes_per_px(&no_sub), bytes_per_px(&on));
        assert_eq!(no_sub.img_type(), on.img_type());
    } else {
        assert!(
            bytes_per_px(&no_sub) < bytes_per_px(&on),
            "RVC2 integer disparity is narrower"
        );
    }
}

#[test]
#[ignore]
fn camera_output_types_follow_platform() {
    if !gate() {
        return;
    }
    let is4 = probe_rvc4();
    for ty in [ImgFrameType::Nv12, ImgFrameType::Bgr888i] {
        let f = first_frame(ty).unwrap().expect("frame");
        assert_eq!(f.img_type(), ty);
    }
    // Planar BGR: accepted at build and start everywhere; RVC4 fails per frame.
    let planar = first_frame(ImgFrameType::Bgr888p);
    if is4 {
        assert!(
            !matches!(planar, Ok(Some(_))),
            "RVC4 must not deliver Bgr888p"
        );
    } else {
        assert!(planar.unwrap().is_some());
    }
}

#[test]
#[ignore]
fn mjpeg_lossless_flag_follows_platform() {
    if !gate() {
        return;
    }
    let dev = open_dev();
    let pipeline = Pipeline::new(&dev).unwrap();
    let cam = pipeline.create::<Camera>().unwrap();
    cam.build(CameraBoardSocket::CamA).unwrap();
    let nv12 = cam
        .request_output(
            (640, 360),
            Some(ImgFrameType::Nv12),
            ImgResizeMode::Crop,
            Some(15.0),
            None,
        )
        .unwrap();
    let enc = pipeline.create::<VideoEncoder>().unwrap();
    enc.set_default_profile_preset(15.0, VideoEncoderProfile::Mjpeg)
        .unwrap();
    enc.set_lossless(true).unwrap(); // Ok on both; RVC4 only logs an error
    nv12.link(&enc.input().unwrap()).unwrap();
    let q = enc.out().unwrap().create_output_queue(4, false).unwrap();
    pipeline.start().unwrap();
    let f = q
        .get(Duration::from_secs(5))
        .unwrap()
        .expect("encoded frame");
    // Reported even where the encode is lossy (RVC4).
    assert!(f.info().lossless);
    assert_eq!(&f.data()[..2], &[0xFF, 0xD8], "JPEG SOI");
    pipeline.stop().unwrap();
}

/// Needs `DEPTHAI_HIT_NN_BLOB` (a BLOB NNArchive path) on RVC4.
#[test]
#[ignore]
fn nn_blob_archive_rejected_on_rvc4() {
    if !gate() {
        return;
    }
    let Some(path) = std::env::var_os("DEPTHAI_HIT_NN_BLOB") else {
        eprintln!("DEPTHAI_HIT_NN_BLOB not set; skipping");
        return;
    };
    let dev = open_dev();
    if !rvc4(&dev) {
        return;
    }
    let p = Pipeline::new(&dev).unwrap();
    let nn = p.create::<NeuralNetwork>().unwrap();
    let archive = NNArchive::open(path).unwrap();
    assert!(nn.set_nn_archive(&archive).is_err());
}

/// Needs `DEPTHAI_HIT_NN_DLC` (a plain DLC NNArchive path) on RVC2.
#[test]
#[ignore]
fn nn_dlc_archive_not_rejected_at_set_time_on_rvc2() {
    if !gate() {
        return;
    }
    let Some(path) = std::env::var_os("DEPTHAI_HIT_NN_DLC") else {
        eprintln!("DEPTHAI_HIT_NN_DLC not set; skipping");
        return;
    };
    let dev = open_dev();
    if rvc4(&dev) {
        return;
    }
    let p = Pipeline::new(&dev).unwrap();
    let nn = p.create::<NeuralNetwork>().unwrap();
    nn.set_nn_archive(&NNArchive::open(path).unwrap()).unwrap();
}

/// A zoo model built for the other platform must Err in `build_camera` (needs internet).
#[test]
#[ignore]
fn detection_build_camera_rejects_wrong_platform_model() {
    if !gate() {
        return;
    }
    let dev = open_dev();
    let other = if rvc4(&dev) { "RVC2" } else { "RVC4" };
    let model = NNModelDescription {
        platform: Some(other.into()),
        ..NNModelDescription::new("luxonis/yolov6-nano:r2-coco-512x288")
    };
    let p = Pipeline::new(&dev).unwrap();
    let cam = p.create::<Camera>().unwrap();
    cam.build(CameraBoardSocket::CamA).unwrap();
    let det = p.create::<DetectionNetwork>().unwrap();
    let r = det.build_camera(&cam, &model, Some(10.0), None);
    assert!(r.is_err(), "{other} model must be rejected");
}

#[test]
#[ignore]
fn imu_report_types_follow_platform() {
    if !gate() {
        return;
    }
    let (is4, name) = {
        let d = open_dev();
        (rvc4(&d), d.connected_imu().unwrap())
    };
    if name.is_empty() || name == "NONE" {
        eprintln!("no IMU; skipping");
        return;
    }
    if !is4 && !name.starts_with("BNO") {
        eprintln!("{name}: LINEAR_ACCELERATION is BNO08x-only; skipping");
        return;
    }
    // LINEAR_ACCELERATION (0x04): not in the named enum; RVC4 skips it.
    let linear = Imus::Other(0x04);
    // Fresh device per run; true if a batch arrives within 2 s.
    let delivers = |extra_raw: bool| -> depthai::Result<bool> {
        let dev = open_dev();
        let p = Pipeline::new(&dev)?;
        let imu = p.create::<Imu>()?;
        imu.enable_sensor(linear, 100)?;
        if extra_raw {
            imu.enable_sensor(Imus::AccelerometerRaw, 100)?;
        }
        let q = imu.out()?.create_output_queue(8, false)?;
        p.start()?;
        let r = q.get(Duration::from_secs(2)).map(|b| b.is_some());
        let _ = p.stop();
        r
    };
    if is4 {
        // Start is Ok; the device node then fails with no sensor left.
        assert!(
            !matches!(delivers(false), Ok(true)),
            "RVC4 skips linear accel"
        );
    } else {
        assert!(delivers(false).unwrap(), "RVC2 BNO linear accel");
    }
    assert!(delivers(true).unwrap(), "raw accel alongside");
}

#[test]
#[ignore]
fn max_usb_speed_follows_platform() {
    if !gate() {
        return;
    }
    let natural = {
        let d = open_dev();
        d.usb_speed().unwrap()
    };
    if natural == UsbSpeed::Unknown {
        eprintln!("not a USB link; skipping");
        return;
    }
    let dev = open_dev_at(Some(UsbSpeed::High));
    if rvc4(&dev) {
        assert_eq!(dev.usb_speed().unwrap(), natural, "cap ignored on RVC4");
    } else {
        assert_eq!(dev.usb_speed().unwrap(), UsbSpeed::High);
    }
}

/// Destructive precondition: needs a device with a cleared EEPROM and
/// `DEPTHAI_HIT_EMPTY_EEPROM=1`.
#[test]
#[ignore]
fn empty_eeprom_calibration_is_ok_but_getters_err() {
    if !gate() || std::env::var_os("DEPTHAI_HIT_EMPTY_EEPROM").is_none() {
        eprintln!("DEPTHAI_HIT_EMPTY_EEPROM not set; skipping");
        return;
    }
    let dev = open_dev();
    let calib = dev.read_calibration().unwrap();
    assert!(calib
        .camera_intrinsics(CameraBoardSocket::CamA, None)
        .is_err());
}

#[test]
#[ignore]
fn sensor_temperature_and_frame_sync_role() {
    if !gate() {
        return;
    }
    let dev = open_dev();
    let is4 = rvc4(&dev);
    // The role RPC is RVC4-only (host skips it for other platforms).
    if is4 {
        let (ok, reason) = dev
            .set_external_frame_sync_role(ExternalFrameSyncRole::Isolated)
            .unwrap();
        let role = dev.external_frame_sync_role().unwrap();
        assert!(ok, "{reason}");
        assert_eq!(role, ExternalFrameSyncRole::Isolated);
    }
    let pipeline = Pipeline::new(&dev).unwrap();
    let cam = pipeline.create::<Camera>().unwrap();
    cam.build(CameraBoardSocket::CamA).unwrap();
    let q = cam
        .request_output(
            (640, 360),
            Some(ImgFrameType::Nv12),
            ImgResizeMode::Crop,
            Some(15.0),
            None,
        )
        .unwrap()
        .create_output_queue(4, false)
        .unwrap();
    pipeline.start().unwrap();
    // Early frames carry no reading until the sensor's first read.
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut t = None;
    while t.is_none() && Instant::now() < deadline {
        if let Some(f) = q.get(Duration::from_millis(500)).unwrap() {
            t = f.sensor_temperature().unwrap();
        }
    }
    pipeline.stop().unwrap();
    match t {
        Some(t) if is4 => assert!((15.0..90.0).contains(&t), "{t} C"),
        _ => eprintln!("sensor temperature: {t:?}"),
    }
}

#[test]
#[ignore]
fn camera_alpha_scaling_range_and_effect() {
    if !gate() {
        return;
    }
    let dev = open_dev();
    let pipeline = Pipeline::new(&dev).unwrap();
    let cam = pipeline.create::<Camera>().unwrap();
    cam.build(CameraBoardSocket::CamA).unwrap();
    let req = |a: f32| {
        cam.request_output_with_alpha(
            (640, 360),
            Some(ImgFrameType::Nv12),
            ImgResizeMode::Crop,
            Some(15.0),
            None,
            Some(a),
        )
    };
    assert!(req(1.5).is_err(), "alpha outside 0..=1");
    let q0 = req(0.0).unwrap().create_output_queue(4, false).unwrap();
    let q1 = req(1.0).unwrap().create_output_queue(4, false).unwrap();
    pipeline.start().unwrap();
    // Compare one capture: both outputs of a source frame share its sequence number.
    let next = |q: &OutputQueue<ImgFrame>| q.get(Duration::from_secs(5)).unwrap().expect("frame");
    let (mut a, mut b) = (next(&q0), next(&q1));
    for _ in 0..30 {
        match a.sequence_num().cmp(&b.sequence_num()) {
            std::cmp::Ordering::Less => a = next(&q0),
            std::cmp::Ordering::Greater => b = next(&q1),
            std::cmp::Ordering::Equal => break,
        }
    }
    assert_eq!(a.sequence_num(), b.sequence_num(), "no same-capture pair");
    if rvc4(&dev) {
        assert_ne!(a.data(), b.data(), "alpha 0 and 1 should frame differently");
    }
    pipeline.stop().unwrap();
}

#[test]
#[ignore]
fn auto_exposure_max_iso_control_is_accepted() {
    if !gate() {
        return;
    }
    // ImgFrame exposes no ISO accessor, so only acceptance and flow are checked.
    let dev = open_dev();
    let pipeline = Pipeline::new(&dev).unwrap();
    let cam = pipeline.create::<Camera>().unwrap();
    cam.build(CameraBoardSocket::CamA).unwrap();
    let q = cam
        .request_output(
            (640, 360),
            Some(ImgFrameType::Nv12),
            ImgResizeMode::Crop,
            Some(15.0),
            None,
        )
        .unwrap()
        .create_output_queue(4, false)
        .unwrap();
    let ctl = cam
        .input_control()
        .unwrap()
        .create_input_queue(4, false)
        .unwrap();
    pipeline.start().unwrap();
    ctl.send(&CameraControl::auto_exposure_max_iso(100).unwrap())
        .unwrap();
    ctl.send(&CameraControl::auto_exposure_limit(10_000).unwrap())
        .unwrap();
    assert!(q.get(Duration::from_secs(3)).unwrap().is_some());
    pipeline.stop().unwrap();
}

//! Hardware integration tests: need an OAK attached and `DEPTHAI_HIT=1`.
//!
//! `DEPTHAI_HIT=1 cargo test -p depthai --test hit -- --ignored --test-threads=1`

use std::time::{Duration, Instant};

use depthai::node::{Camera, Imu, Node, StereoDepth, Sync, VideoEncoder};
use depthai::{
    CameraBoardSocket, Device, ImgFrame, ImgFrameType, ImgResizeMode, ImuSensor, LengthUnit,
    Message, Output, OutputQueue, Pipeline,
};

fn gate() -> bool {
    if std::env::var_os("DEPTHAI_HIT").is_none() {
        eprintln!("DEPTHAI_HIT not set; skipping");
        return false;
    }
    true
}

/// A colour camera with one NV12 output.
fn nv12_camera(p: &Pipeline, size: (u32, u32), fps: f32) -> (Camera, Output<ImgFrame>) {
    let cam = p.create::<Camera>().unwrap();
    cam.build(CameraBoardSocket::CamA).unwrap();
    let nv12 = Some(ImgFrameType::Nv12);
    let out = cam
        .request_output(size, nv12, ImgResizeMode::Crop, Some(fps), None)
        .unwrap();
    (cam, out)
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
        // RVC4 pads the buffer past the last row.
        for eye in [&l, &r] {
            assert_eq!((eye.width(), eye.height()), (640, 400));
            assert!(eye.data().len() >= (eye.stride() * eye.height()) as usize);
        }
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
    assert!(r.data().len() >= 640 * 400);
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
    let align = p.create::<depthai::node::ImageAlign>().unwrap();
    align.input().unwrap();
    align.input_align_to().unwrap();
    assert_eq!(align.type_name().unwrap(), "ImageAlign");
    align.output_aligned().unwrap();
    align.passthrough_input().unwrap();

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
    let (_, out) = nv12_camera(&pipeline, (320, 240), 30.0);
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

/// Depth aligned to the colour camera's picture comes in one Sync group with that picture: same
/// grid, same exposure. CamA runs at the eyes' rate, so it shares their trigger (no Gate: a
/// thinned colour stream free-runs, measured 2026-12-21).
#[test]
#[ignore]
fn image_align_pairs_depth_with_the_colour_frame() {
    if !gate() {
        return;
    }
    use depthai::node::ImageAlign;
    use depthai::StereoPresetMode;
    let dev = open_dev();
    let pipeline = Pipeline::new(&dev).unwrap();
    let eye = |socket| {
        let cam = pipeline.create::<Camera>().unwrap();
        cam.build(socket).unwrap();
        let gray = Some(ImgFrameType::Gray8);
        cam.request_output(
            (640, 400),
            gray,
            ImgResizeMode::Crop,
            Some(30.0),
            Some(false),
        )
        .unwrap()
    };
    let stereo = pipeline.create::<StereoDepth>().unwrap();
    stereo
        .set_default_profile_preset(StereoPresetMode::Robotics)
        .unwrap();
    eye(CameraBoardSocket::CamB)
        .link(&stereo.left().unwrap())
        .unwrap();
    eye(CameraBoardSocket::CamC)
        .link(&stereo.right().unwrap())
        .unwrap();
    let colour = pipeline.create::<Camera>().unwrap();
    colour.build(CameraBoardSocket::CamA).unwrap();
    let bgr = Some(ImgFrameType::Bgr888i);
    let picture = colour
        .request_output(
            (312, 312),
            bgr,
            ImgResizeMode::Stretch,
            Some(30.0),
            Some(false),
        )
        .unwrap();
    let align = pipeline.create::<ImageAlign>().unwrap();
    align.set_num_frames_pool(24).unwrap();
    stereo
        .depth()
        .unwrap()
        .link(&align.input().unwrap())
        .unwrap();
    picture.link(&align.input_align_to().unwrap()).unwrap();
    let sync = pipeline.create::<Sync>().unwrap();
    sync.set_sync_threshold(Duration::from_millis(5)).unwrap();
    picture.link(&sync.input("rgb").unwrap()).unwrap();
    let depth_in = sync.input("depth").unwrap();
    depth_in.set_blocking(false).unwrap();
    depth_in.set_max_size(16).unwrap();
    align.output_aligned().unwrap().link(&depth_in).unwrap();
    let q = sync.out().unwrap().create_output_queue(4, false).unwrap();
    pipeline.start().unwrap();

    let first = q.get(Duration::from_secs(5)).unwrap();
    assert!(first.is_some(), "no group in 5 s");
    let (mut got, mut gap_max, mut k_said, mut all_zero) = (0, Duration::ZERO, false, 0);
    let start = Instant::now();
    while got < 30 {
        let g = q
            .get(Duration::from_secs(2))
            .unwrap()
            .expect("a group within 2 s");
        let rgb: ImgFrame = g.get("rgb").unwrap().unwrap();
        let depth: ImgFrame = g.get("depth").unwrap().unwrap();
        assert_eq!(depth.img_type(), ImgFrameType::Raw16);
        assert_eq!((depth.width(), depth.height()), (312, 312));
        assert_eq!(
            depth.instance_num(),
            CameraBoardSocket::CamA.to_raw() as u32
        );
        let gap = rgb.timestamp().abs_diff(depth.timestamp());
        assert!(gap < Duration::from_millis(2), "gap {gap:?}");
        gap_max = gap_max.max(gap);
        // Row by row over the stride: a row may be padded.
        let rows = depth.data().chunks(depth.stride() as usize).take(312);
        let row = |r: &[u8]| {
            r[..312 * 2]
                .chunks_exact(2)
                .filter(|p| *p != [0, 0])
                .count()
        };
        let valid: usize = rows.map(row).sum();
        // The first map after the start can be empty (2026-12-21: 1 of 30).
        all_zero += usize::from(valid == 0);
        let k = depth.intrinsics().unwrap();
        assert!(k.iter().flatten().all(|v| v.is_finite()), "{k:?}");
        if !std::mem::replace(&mut k_said, true) {
            eprintln!("aligned K {k:?}, colour K {:?}", rgb.intrinsics().unwrap());
            let (to, t) = depth.extrinsics(false, LengthUnit::Meter).unwrap();
            eprintln!("aligned extrinsics to {to:?} {t:?}");
            assert_eq!(t[3], [0.0, 0.0, 0.0, 1.0]);
            for row in &t[..3] {
                let norm = row[..3].iter().map(|v| v * v).sum::<f32>();
                assert!((norm - 1.0).abs() < 1e-3, "no rotation: {t:?}");
            }
        }
        got += 1;
    }
    let rate = got as f64 / start.elapsed().as_secs_f64();
    eprintln!("{got} groups, {rate:.1}/s, gap max {gap_max:?}, {all_zero} all zero");
    assert!(all_zero < got, "every aligned map all zero");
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
    let (cam, out) = nv12_camera(&pipeline, (320, 240), 30.0);
    let initial = CameraControl::manual_focus(130).unwrap();
    cam.set_initial_control(&initial).unwrap();
    let q = out.create_output_queue(4, false).unwrap();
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
    // ImgFrame exposes no ISO accessor, so only acceptance and flow are checked.
    ctl.send(&CameraControl::auto_exposure_max_iso(100).unwrap())
        .unwrap();
    ctl.send(&CameraControl::auto_exposure_limit(10_000).unwrap())
        .unwrap();
    assert!(
        q.get(Duration::from_secs(3)).unwrap().is_some(),
        "frames keep flowing after a runtime control"
    );
}

// ---- platform-gated checks (RVC2 vs RVC4) ----
//
// `Pipeline::stop` closes the device, so every pipeline below gets a fresh `Device`.

use depthai::node::DetectionNetwork;
use depthai::{ExternalFrameSyncRole, NNModelDescription, Platform, VideoEncoderProfile};

/// Open the first device, retrying while an RVC2 reboots after the previous close.
fn open_dev() -> Device {
    let mut last = None;
    for _ in 0..10 {
        match Device::open(None, None) {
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

/// Start a one-camera pipeline on a fresh device and return the first frame of
/// `request_output`. Panics if the pipeline does not start, so `Err` is the queue's.
fn first_frame(ty: ImgFrameType) -> depthai::Result<Option<ImgFrame>> {
    let dev = open_dev();
    let pipeline = Pipeline::new(&dev).unwrap();
    let cam = pipeline.create::<Camera>().unwrap();
    cam.build(CameraBoardSocket::CamA).unwrap();
    let q = cam
        .request_output((640, 360), Some(ty), ImgResizeMode::Crop, Some(15.0), None)
        .unwrap()
        .create_output_queue(4, false)
        .unwrap();
    pipeline.start().unwrap();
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
        // The node stops: no frame arrives, or the queue closes. Any other error is a failure.
        match planar {
            Ok(None) => {}
            Err(e) if e.to_string().contains("MessageQueue was closed") => {}
            other => panic!("RVC4 must not deliver Bgr888p: {other:?}"),
        }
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
    let (_, nv12) = nv12_camera(&pipeline, (640, 360), 15.0);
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
    let linear = ImuSensor::Other(0x04);
    // Fresh device per run; true if a batch arrives within 10 s (an OAK 4
    // sends its first one after about 4 s).
    let delivers = |extra_raw: bool| -> depthai::Result<bool> {
        let dev = open_dev();
        let p = Pipeline::new(&dev)?;
        let imu = p.create::<Imu>()?;
        imu.enable_sensor(linear, 100)?;
        if extra_raw {
            imu.enable_sensor(ImuSensor::AccelerometerRaw, 100)?;
        }
        let q = imu.out()?.create_output_queue(8, false)?;
        p.start()?;
        let r = q.get(Duration::from_secs(10)).map(|b| b.is_some());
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
    let (_, out) = nv12_camera(&pipeline, (640, 360), 15.0);
    let q = out.create_output_queue(4, false).unwrap();
    pipeline.start().unwrap();
    // Early frames carry no reading until the sensor's first read.
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut t = None;
    while t.is_none() && Instant::now() < deadline {
        if let Some(f) = q.get(Duration::from_millis(500)).unwrap() {
            t = f.sensor_temperature().unwrap();
        }
    }
    pipeline.stop().unwrap();
    eprintln!("sensor temperature: {t:?}");
    if is4 {
        let t = t.expect("a temperature on RVC4");
        assert!((15.0..90.0).contains(&t), "{t} C");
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

/// RF-DETR segmentation parsed on the device, which goes on when the host has let go of the model.
/// `DEPTHAI_RFDETR_ARCHIVE` names the RVC4 archive.
#[test]
#[ignore]
fn rfdetr_parser_gives_a_mask() {
    if !gate() {
        return;
    }
    let Some(archive) = std::env::var_os("DEPTHAI_RFDETR_ARCHIVE") else {
        eprintln!("DEPTHAI_RFDETR_ARCHIVE not set; skipping");
        return;
    };
    use depthai::node::{NeuralNetwork, RfdetrParser};
    use depthai::NNArchive;
    std::env::set_var("DEPTHAI_RECONNECT_TIMEOUT", "0");
    let archive = NNArchive::open(archive).unwrap();
    let size = archive.input_size(0).unwrap().expect("an input size");
    let dev = open_dev();
    let pipeline = Pipeline::new(&dev).unwrap();
    let cam = pipeline.create::<Camera>().unwrap();
    cam.build(CameraBoardSocket::CamA).unwrap();
    let bgr = Some(ImgFrameType::Bgr888i);
    let frames = cam
        .request_output(size, bgr, ImgResizeMode::Crop, Some(10.0), Some(false))
        .unwrap();
    let nn = pipeline.create::<NeuralNetwork>().unwrap();
    nn.set_other_model_format(&archive).unwrap();
    frames.link(&nn.input().unwrap()).unwrap();
    let parser = pipeline.create::<RfdetrParser>().unwrap();
    parser.build_output(&nn.out().unwrap(), &archive).unwrap();
    let q = parser.out().unwrap().create_output_queue(2, false).unwrap();
    pipeline.start().unwrap();
    // SAFETY: the start is over and depthai's own reconnect is off.
    let gone = [(); 2].map(|()| unsafe { nn.remove_asset("__model") }.unwrap());
    assert_eq!(gone, [true, false]);
    let result = q
        .get(Duration::from_secs(20))
        .unwrap()
        .expect("an ImgDetections within 20 s");
    let mask = (
        result.segmentation_mask_width().unwrap(),
        result.segmentation_mask_height().unwrap(),
    );
    let found = result.detections().unwrap();
    eprintln!("mask {mask:?}, {} bytes, {found:?}", result.data().len());
    assert_eq!(mask, (size.0 as usize, size.1 as usize));
    assert_eq!(result.data().len(), mask.0 * mask.1);
    let known = |&p: &u8| p == 255 || usize::from(p) < found.len();
    assert!(result.data().iter().all(known), "a pixel of no detection");
    pipeline.stop().unwrap();
}

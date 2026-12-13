// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0
use super::*;
use crate::WeldProducer;

#[test]
fn weld_preserves_both_reported_authentication_roles() {
    for is_proxy in [true, false] {
        let event = welding_0_15::NavigationEvent::AuthChallenged {
            id: 2,
            origin_url: "https://a.test/app".into(),
            host: "a.test".into(),
            port: 443,
            realm: "members".into(),
            scheme: "Basic".into(),
            is_proxy,
        };
        let WebSurfaceEvent::AuthenticationRequested(challenge) =
            map_event(CefSurfaceEvent::Navigation(event), None)
        else {
            panic!("not an actionable challenge")
        };
        assert_eq!(challenge.protection_space.is_proxy, Some(is_proxy));
        assert_eq!(challenge.protection_space.scheme, "basic");
    }
}

#[test]
fn terminal_producer_failure_and_download_lifecycle_are_not_diagnostic_strings() {
    use inker::SurfaceDownloadEvent as Download;
    use welding_0_15::NavigationEvent as Event;
    let id = u32::MAX;
    let wire_id = u64::from(id);
    let path = std::path::PathBuf::from("保存.txt");
    let map = |event| map_event(CefSurfaceEvent::Navigation(event), None);
    assert_eq!(
        map(Event::DownloadStarted {
            id,
            url: "https://a.test".into(),
            suggested_filename: "save.txt".into(),
            destination_path: path.clone(),
            total_bytes_expected: None
        }),
        WebSurfaceEvent::Download(Download::Started {
            id: wire_id,
            url: "https://a.test".into(),
            suggested_filename: "save.txt".into(),
            destination_path: path.clone(),
            total_bytes_expected: None
        })
    );
    assert_eq!(
        map(Event::DownloadProgress {
            id,
            bytes_received: 47,
            total_bytes_expected: Some(87)
        }),
        WebSurfaceEvent::Download(Download::Progress {
            id: wire_id,
            bytes_received: 47,
            total_bytes_expected: Some(87)
        })
    );
    for error in [None, Some("write failed".to_owned())] {
        assert_eq!(
            map(Event::DownloadFinished {
                id,
                destination_path: path.clone(),
                error: error.clone()
            }),
            WebSurfaceEvent::Download(Download::Finished {
                id: wire_id,
                destination_path: path.clone(),
                error
            })
        );
    }
    assert_eq!(
        map(Event::DownloadCancelled {
            id,
            destination_path: path
        }),
        WebSurfaceEvent::Download(Download::Cancelled { id: wire_id })
    );
    assert_eq!(
        map_event(
            CefSurfaceEvent::ProducerFailed {
                message: "device removed".into()
            },
            None
        ),
        WebSurfaceEvent::ProcessCrashed {
            reason: "device removed".into()
        }
    );
}

fn bitmap(size: (u32, u32), bytes: usize) -> NativeFrame {
    NativeFrame::CpuBitmap(welding_0_15::native_frame::CpuBitmap {
        data: vec![123; bytes],
        size: dpi::PhysicalSize::new(size.0, size.1),
        format: wgpu::TextureFormat::Bgra8UnormSrgb,
        generation: 77,
    })
}

#[test]
fn software_paint_upload_holds_the_original_device_identity_and_transport() {
    let (page, log) = recording_surface();
    let (device, queue) = wgpu::Device::noop(&Default::default());
    let page = page.with_popup_host(HostWgpuContext::new(device.clone(), queue));
    log.borrow_mut().native = Some(Ok(bitmap((2, 3), 24)));
    let mut producer = WeldProducer::new(Box::new(page));
    let frame = producer.acquire_frame().unwrap().unwrap();
    assert_eq!(frame.format, SurfaceTextureFormat::Bgra8UnormSrgb);
    assert_eq!(frame.resource_epoch, 77);
    let native = into_welding_native_frame(frame).unwrap();
    let NativeFrame::HostImportedTexture {
        frame,
        device: owner,
    } = native
    else {
        panic!("not an uploaded bitmap")
    };
    assert_eq!(owner, device);
    assert_eq!(frame.texture.format(), wgpu::TextureFormat::Bgra8UnormSrgb);
    assert_eq!((frame.size.width, frame.size.height), (2, 3));
    assert_eq!(
        producer
            .as_web_surface()
            .unwrap()
            .capabilities()
            .frame_transport,
        WebFrameTransportMode::CpuSnapshot
    );
    assert!(producer.acquire_frame().unwrap().is_none());
}

#[test]
fn malformed_bitmaps_transfer_mismatches_and_native_errors_are_not_missing_paints() {
    let (surface, log) = recording_surface();
    let (device, queue) = wgpu::Device::noop(&Default::default());
    let mut page = surface.with_popup_host(HostWgpuContext::new(device, queue));
    for frame in [
        Ok(bitmap((2, 2), 3)),
        Ok(bitmap((u32::MAX, 1), 0)),
        Ok(bitmap((0, 1), 0)),
        Err(welding_0_15::ImportError::FrameCopy("copy failed".into()).into()),
    ] {
        log.borrow_mut().native = Some(frame);
        assert!(matches!(
            page.acquire_frame(),
            Err(SurfaceError::FrameAcquisitionFailed(_))
        ));
    }
    log.borrow_mut().transfer = welding_0_15::FrameTransfer::GpuOnly;
    log.borrow_mut().native = Some(Ok(bitmap((1, 1), 4)));
    assert!(matches!(
        page.acquire_frame(),
        Err(SurfaceError::FrameAcquisitionFailed(_))
    ));
}

fn widget() -> PopupRect {
    PopupRect {
        x: -8,
        y: 92,
        width: 160,
        height: 32,
    }
}

#[test]
fn ime_preserves_native_ranges_and_rejects_invalid_selection_before_dispatch() {
    let (surface, log) = recording_surface();
    let mut page = WeldProducer::new(Box::new(surface));
    assert!(page.accepts_ime());
    for selection in [Some((1, 2)), None] {
        page.send_ime_input(SurfaceImeEvent::Preedit {
            text: "a🦦字".into(),
            selection,
        })
        .unwrap();
    }
    assert!(matches!(
        page.send_ime_input(SurfaceImeEvent::Preedit {
            text: "🦦".into(),
            selection: Some((1, 2))
        }),
        Err(SurfaceError::InputFailed(_))
    ));
    page.send_ime_input(SurfaceImeEvent::Commit("🦦".into()))
        .unwrap();
    page.send_ime_input(SurfaceImeEvent::Finish {
        keep_selection: true,
    })
    .unwrap();
    page.send_ime_input(SurfaceImeEvent::Cancel).unwrap();
    log.borrow_mut().composition = Some(ImeComposition {
        bounds: widget(),
        selection_start: 6,
        selection_end: 8,
    });
    let composition = page.poll_ime_composition().unwrap();
    assert_eq!(composition.bounds, map_rect(widget()));
    assert_eq!(composition.selection, (6, 8));
    assert!(page.poll_ime_composition().is_none());
    let log = log.borrow();
    assert_eq!(
        log.preedit,
        [("a🦦字".into(), (1, 3)), ("a🦦字".into(), (4, 4))]
    );
    assert_eq!(log.committed, ["🦦"]);
    assert_eq!(log.finished, [true]);
    assert!(log.cancelled);
    assert!(log.keys.is_empty());
}

#[test]
fn supplementary_keyboard_text_is_inserted_once_without_truncated_chars() {
    let (mut surface, log) = recording_surface();
    surface
        .notify_keyboard(keyboard(true, Some("a🦦b")))
        .unwrap();
    surface
        .notify_keyboard(keyboard(false, Some("a🦦b")))
        .unwrap();
    let log = log.borrow();
    assert_eq!(log.committed, ["a🦦b"]);
    assert_eq!(log.keys.len(), 2);
    assert_eq!(log.keys[0].kind, KeyEventKind::RawKeyDown);
    assert_eq!(log.keys[1].kind, KeyEventKind::KeyUp);
}

#[test]
fn only_finite_positive_scale_reaches_the_native_producer() {
    let (surface, log) = recording_surface();
    let mut page = WeldProducer::new(Box::new(surface));
    for invalid in [f32::NAN, f32::INFINITY, 0., -1.] {
        assert!(matches!(
            page.set_scale_factor(invalid),
            Err(SurfaceError::InputFailed(_))
        ));
    }
    page.set_scale_factor(1.25).unwrap();
    page.set_visible(false).unwrap();
    page.set_visible(true).unwrap();
    assert_eq!(log.borrow().scales, [1.25]);
    assert_eq!(log.borrow().visibility, [false, true]);
}

#[test]
fn popup_uses_the_host_device_and_remains_visible_between_paints_until_closed() {
    let (mut surface, log) = recording_surface();
    log.borrow_mut().popup = Some(widget());
    log.borrow_mut().paint = true;
    assert!(surface.acquire_popup().unwrap().is_none());
    assert!(surface.popup_rect().is_none());
    assert!(
        matches!(surface.web_capabilities().popups, WebFeatureStatus::Partial { detail } if detail.contains("need a host device"))
    );
    let (device, queue) = wgpu::Device::noop(&Default::default());
    let surface = surface.with_popup_host(HostWgpuContext::new(device, queue));
    assert!(
        matches!(surface.web_capabilities().popups, WebFeatureStatus::Partial { detail } if detail.contains("textures are exposed"))
    );
    let mut page = WeldProducer::new(Box::new(surface));
    let popup = page.acquire_popup_frame().unwrap().unwrap();
    assert_eq!(
        popup.rect,
        inker::SurfaceRect {
            x: -8,
            y: 92,
            width: 160,
            height: 32
        }
    );
    assert_eq!((popup.frame.width, popup.frame.height), (160, 32));
    assert_eq!(popup.frame.format, SurfaceTextureFormat::Bgra8Unorm);
    assert_eq!(popup.frame.resource_epoch, 42);
    assert!(matches!(popup.frame.sync, inker::SurfaceSyncHandle::None));
    let Err(frame) = into_welding_native_frame(popup.frame) else {
        panic!("wrong importer")
    };
    let recovered = into_welding_popup_texture(frame).unwrap();
    assert_eq!(recovered.texture.size(), recovered.size);
    assert_eq!(recovered.generation, 42);
    assert!(page.acquire_popup_frame().unwrap().is_none());
    assert_eq!(page.popup_rect(), Some(popup.rect));
    log.borrow_mut().popup = None;
    assert!(page.popup_rect().is_none());
    assert!(page.acquire_popup_frame().unwrap().is_none());
}

#[test]
fn popup_formats_preserve_transfer_function_and_reject_unknown_formats() {
    use wgpu::TextureFormat as F;
    for (native, expected) in [
        (F::Bgra8Unorm, SurfaceTextureFormat::Bgra8Unorm),
        (F::Rgba8Unorm, SurfaceTextureFormat::Rgba8Unorm),
        (F::Bgra8UnormSrgb, SurfaceTextureFormat::Bgra8UnormSrgb),
        (F::Rgba8UnormSrgb, SurfaceTextureFormat::Rgba8UnormSrgb),
    ] {
        assert_eq!(map_texture_format(native), expected);
    }
    assert!(matches!(
        map_texture_format(F::Depth32Float),
        SurfaceTextureFormat::Other(_)
    ));
}

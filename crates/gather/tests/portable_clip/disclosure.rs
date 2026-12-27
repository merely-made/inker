use super::*;
use eidetic::clip_profile::ClipAnchorV1;

fn marked_record() -> PortableClipV1 {
    let mut record = clip();
    record.title = "PRIVATE_LABEL".into();
    record.clip_id = "PRIVATE_ID".into();
    record.capture_id = "PRIVATE_CAPTURE".into();
    record.source = ClipSourceV1 {
        owner: Some("PRIVATE_OWNER".into()),
        entity: "file:///PRIVATE_PATH".into(),
        revision: Some("PRIVATE_REV".into()),
    };
    record.anchors.push(ClipAnchorV1 {
        source: "PRIVATE_LOCATOR".into(),
        representation: Some("PRIVATE_OBSERVED".into()),
        units: "utf8-bytes".into(),
        selector: json!({"part":"selected","prefix":"PRIVATE_PREFIX","suffix":"PRIVATE_SIBLING"}),
        evidence: json!({"geometry":"PRIVATE_GEOMETRY"}),
    });
    record.tags.push(ClipTagV1 {
        owner: "PRIVATE_TAG_OWNER".into(),
        concept: "PRIVATE_TAG".into(),
        label: "PRIVATE_LABEL".into(),
        target: "PRIVATE_ID".into(),
        statement_id: "PRIVATE_ASSERTION".into(),
        asserter: None,
        scope: json!("PRIVATE_SCOPE"),
        asserted_at_ms: Some(2),
    });
    record.source_evidence = json!({
        "link":{"from":"selected","to":"PRIVATE_SIBLING"},
        "thumbnail":"PRIVATE_THUMBNAIL", "form":"PRIVATE_CONTROL",
        "count":3,"note":"PRIVATE_EVIDENCE"
    });
    record
}

fn approval() -> Approval {
    Approval {
        roots: vec!["selected".into()],
        title: "Quotation".into(),
        credit: Some("Approved author".into()),
        links: vec![InternalLink {
            from: "selected".into(),
            to: "PRIVATE_asset_key".into(),
        }],
    }
}

#[test]
fn selected_parts_do_not_disclose_sibling_metadata() {
    pollster::block_on(async {
        let mut store = MemoryBackend::new();
        let mut asset = part("PRIVATE_asset_key", b"illustration", &[]);
        asset.media_type = "text/plain;name=PRIVATE_NAME".into();
        asset.role = "PRIVATE_role".into();
        let id = retain_clip(
            &mut store,
            None,
            marked_record(),
            vec![
                part("PRIVATE_SIBLING", b"PRIVATE_CONTENT", &[]),
                asset,
                part("selected", "café".as_bytes(), &["PRIVATE_asset_key"]),
            ],
            vec![part("PRIVATE_BACKING", b"SECRET", &[])],
            &context("test"),
            limits(),
        )
        .await
        .unwrap();
        let original = load(&mut store, id).await;
        let verified = export_reviewed_clip(&mut store, None, id, &approval(), limits())
            .await
            .unwrap();
        let wire = serde_json::to_string(&verified).unwrap();
        assert!(!wire.contains("PRIVATE"));
        let package: ClipPackageV1 = serde_json::from_str(&wire).unwrap();
        assert_eq!(
            package.clip.source.owner.as_deref(),
            Some("Approved author")
        );
        assert_eq!(package.clip.title, "Quotation");
        assert_eq!(package.clip.parts.len(), 2);
        assert_eq!(package.clip.parts[0].name, "p0");
        assert_eq!(package.clip.parts[0].dependencies, ["p1"]);
        assert_eq!(package.clip.parts[1].name, "p1");
        assert_eq!(package.payloads.len(), 2);
        assert_eq!(package.payloads[0].bytes, "café".as_bytes());
        assert_eq!(package.payloads[1].bytes, b"illustration");
        let reading = SelectionReading::read(&package.clip).unwrap();
        assert_eq!(reading.roots, ["p0"]);
        assert_eq!(
            reading.links,
            [InternalLink {
                from: "p0".into(),
                to: "p1".into()
            }]
        );
        validate_reviewed_clip(&verified.clip, &package, limits()).unwrap();
        let legacy = export_selected_clip(&mut store, None, id, &approval().roots, limits())
            .await
            .unwrap();
        assert!(!serde_json::to_string(&legacy).unwrap().contains("PRIVATE"));
        let mut bad_approval = approval();
        bad_approval.links[0].to = "PRIVATE_SIBLING".into();
        assert!(
            export_reviewed_clip(&mut store, None, id, &bad_approval, limits())
                .await
                .is_err()
        );

        let marked = marked_record();
        for field in [
            "title",
            "clip_id",
            "capture_id",
            "source",
            "anchors",
            "tags",
            "source_evidence",
            "credit",
        ] {
            let mut broken = package.clone();
            match field {
                "title" => broken.clip.title = marked.title.clone(),
                "clip_id" => broken.clip.clip_id = marked.clip_id.clone(),
                "capture_id" => broken.clip.capture_id = marked.capture_id.clone(),
                "source" => broken.clip.source = marked.source.clone(),
                "anchors" => broken.clip.anchors = marked.anchors.clone(),
                "tags" => broken.clip.tags = marked.tags.clone(),
                "source_evidence" => broken.clip.source_evidence = marked.source_evidence.clone(),
                "credit" => broken.clip.source.owner = None,
                _ => unreachable!(),
            }
            assert_eq!(broken.payloads, package.payloads);
            assert_eq!(broken.clip.parts, package.clip.parts);
            validate_package(&broken, limits()).unwrap();
            assert!(
                validate_reviewed_clip(&verified.clip, &broken, limits()).is_err(),
                "{field}"
            );
            assert!(
                validate_reviewed_clip(&broken.clip, &broken, limits()).is_err(),
                "{field}"
            );
        }
        let directory = tempfile::tempdir().unwrap();
        let mut receiver = muniment::FjallStore::open(directory.path()).unwrap();
        let copy = import_clip_package(&mut receiver, None, &package, &context("guest"), limits())
            .await
            .unwrap();
        drop(receiver);
        let mut receiver = muniment::FjallStore::open(directory.path()).unwrap();
        let reopened = read_local_clip(&mut receiver, None, copy, limits())
            .await
            .unwrap();
        assert_eq!(reopened.clip, verified.clip);
        assert_eq!(reopened.payloads, verified.payloads);
        assert_eq!(
            export_whole_clip(&mut receiver, None, copy, limits())
                .await
                .unwrap(),
            verified
        );
        assert_eq!(load(&mut store, id).await, original);
    });
}

#[cfg(feature = "clip")]
#[test]
fn pixels_only_crop_omits_text_geometry_and_uncropped_pixels() {
    use gather::clip::{ClipRect, capture_pixels};
    use image::ImageEncoder;
    let mut image = image::RgbaImage::from_pixel(3000, 8, image::Rgba([44, 55, 66, 255]));
    for y in 0..8 {
        image.put_pixel(0, y, image::Rgba([255, 0, 0, 255]));
    }
    let mut png = vec![];
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(image.as_raw(), 3000, 8, image::ExtendedColorType::Rgba8)
        .unwrap();
    let rect = ClipRect {
        x: 2.0,
        y: 1.0,
        width: 1200.0,
        height: 2.0,
    };
    let capture = capture_pixels(&png, (1500, 4), &rect).unwrap();
    assert_eq!(capture.bounds, (4, 2, 2400, 4));
    assert!(capture.intersects(&ClipRect {
        x: 1.,
        y: 1.,
        width: 2.,
        height: 1.
    }));
    assert!(!capture.intersects(&ClipRect {
        x: 0.,
        y: 1.,
        width: 2.,
        height: 1.
    }));
    assert!(
        capture_pixels(
            &png,
            (1500, 4),
            &ClipRect {
                x: -3.,
                y: 1.,
                width: 2.,
                height: 1.
            }
        )
        .is_none()
    );
    pollster::block_on(async {
        let mut store = MemoryBackend::new();
        let crop = PartInput {
            name: "selected".into(),
            role: "crop".into(),
            media_type: "image/png".into(),
            bytes: capture.png_bytes,
            dependencies: vec![],
        };
        let id = retain_clip(
            &mut store,
            None,
            marked_record(),
            vec![crop, part("text", b"PRIVATE_TEXT", &[])],
            vec![],
            &context("test"),
            limits(),
        )
        .await
        .unwrap();
        let approved = Approval {
            links: vec![],
            ..approval()
        };
        let package = export_reviewed_clip(&mut store, None, id, &approved, limits())
            .await
            .unwrap();
        assert!(!serde_json::to_string(&package).unwrap().contains("PRIVATE"));
        assert_eq!(package.payloads.len(), 1);
        let pixels = image::load_from_memory(&package.payloads[0].bytes)
            .unwrap()
            .into_rgba8();
        assert_eq!(pixels.dimensions(), (2400, 4));
        assert!(pixels.pixels().all(|p| p.0 == [44, 55, 66, 255]));
    });
}

#[test]
fn a_local_guest_read_never_implies_an_export_grant() {
    pollster::block_on(async {
        let mut store = MemoryBackend::new();
        let mut record = clip();
        record.source_evidence = json!({"custody":"invited-selection/v1","selection":{"version":1,"roots":["body"],"links":[]}});
        let id = retain_clip(
            &mut store,
            None,
            record,
            vec![part("body", b"private copy", &[])],
            vec![],
            &context("guest"),
            limits(),
        )
        .await
        .unwrap();
        let local = read_local_clip(&mut store, None, id, limits())
            .await
            .unwrap();
        assert_eq!(local.payloads[0].bytes, b"private copy");
        assert!(requires_export_grant(&local.clip));
        assert!(
            export_whole_clip(&mut store, None, id, limits())
                .await
                .is_err()
        );
        assert!(
            export_selected_clip(&mut store, None, id, &["body".into()], limits())
                .await
                .is_err()
        );
        assert!(
            export_reviewed_clip(
                &mut store,
                None,
                id,
                &Approval::anonymous(&["body".into()]),
                limits()
            )
            .await
            .is_err()
        );
    });
}

#[test]
fn timed_selection_exports_duration_not_source_track_or_offset() {
    pollster::block_on(async {
        let mut store = MemoryBackend::new();
        let mut clip = marked_record();
        let mut anchor = segment_anchor("selected", 4000, 8000);
        anchor.selector["track"] = json!("PRIVATE_TRACK");
        anchor.selector["start"] = json!(270_000);
        anchor.evidence = json!("PRIVATE_RECORDING");
        clip.anchors.push(anchor);
        let mut body = part(
            "selected",
            include_bytes!("../fixtures/portable_clip/voice.wav"),
            &[],
        );
        body.media_type = "audio/wav".into();
        body.role = "segment".into();
        let id = retain_clip(
            &mut store,
            None,
            clip,
            vec![body],
            vec![],
            &context("reader"),
            limits(),
        )
        .await
        .unwrap();
        let selection = export_reviewed_clip(
            &mut store,
            None,
            id,
            &Approval {
                links: vec![],
                ..approval()
            },
            limits(),
        )
        .await
        .unwrap();
        validate_reviewed_clip(&selection.clip, &selection, limits()).unwrap();
        assert_eq!(selection.clip.anchors, [segment_anchor("p0", 4000, 8000)]);
        assert!(
            !serde_json::to_string(&selection)
                .unwrap()
                .contains("PRIVATE")
        );
    });
}

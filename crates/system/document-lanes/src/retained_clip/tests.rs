use super::*;
use async_trait::async_trait;
use inker::SessionEngine;

#[test]
fn retained_clip_read_keeps_storage_refusal_display() {
    struct UnsupportedStore;
    type StoreResult<T> = std::result::Result<T, muniment::error::StoreError>;

    #[cfg_attr(not(target_arch = "wasm32"), async_trait)]
    #[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
    impl eidetic::Backend for UnsupportedStore {
        async fn get(&self, _key: &str) -> StoreResult<Option<Vec<u8>>> {
            Err(muniment::error::StoreError::Backend("disk failed".into()))
        }
        async fn put(&self, _key: &str, _bytes: &[u8]) -> StoreResult<()> {
            unreachable!("read does not write")
        }
        async fn delete(&self, _key: &str) -> StoreResult<()> {
            unreachable!("read does not delete")
        }
        async fn list(&self, _prefix: &str) -> StoreResult<Vec<String>> {
            unreachable!("read does not list")
        }
        async fn scan(&self, _start: &str, _end: &str) -> StoreResult<Vec<String>> {
            unreachable!("read does not scan")
        }
        async fn apply(&self, _ops: &[eidetic::WriteOp]) -> StoreResult<()> {
            unreachable!("read does not apply writes")
        }
    }

    pollster::block_on(async {
        let mut store = UnsupportedStore;
        let error = read_store(
            &mut store,
            None,
            ManifestId::of_blob(b"retained-id"),
            limits(),
        )
        .await
        .err()
        .expect("storage refusal");
        assert_eq!(error.message, "backend: disk failed");
    });
}

#[test]
fn retained_clip_semantic_missing_error_keeps_its_message() {
    pollster::block_on(async {
        let mut store = eidetic::MemoryBackend::new();
        let error = read_store(
            &mut store,
            None,
            ManifestId::of_blob(b"missing-retained-id"),
            limits(),
        )
        .await
        .err()
        .expect("missing clip");
        assert_eq!(error.message, "retained clip missing");
    });
}

fn limits() -> ClipLimits {
    ClipLimits {
        max_parts: 16,
        max_bytes: 1024 * 1024,
        max_record_bytes: 128 * 1024,
    }
}
fn context() -> gather::portable_clip::CaptureContext {
    gather::portable_clip::CaptureContext {
        source: eidetic::clip_profile::ClipSourceV1 {
            owner: Some("shared-content-test".into()),
            entity: "selected".into(),
            revision: None,
        },
        capture_id: "shared-content-test".into(),
        provenance: eidetic::ProvenanceRecord::self_imported("explicit selected content"),
        trust: eidetic::TrustEnvelope::self_asserted(),
        captured_at: eidetic::Timestamp(7),
    }
}
#[test]
fn shared_text_clip_has_original_evidence_and_a_real_pelt_session() {
    pollster::block_on(async {
        let mut store = eidetic::MemoryBackend::new();
        let selected = serde_json::from_str(include_str!(
            "../../../../gather/tests/fixtures/portable_clip/knot.json"
        ))
        .unwrap();
        let id = gather::portable_clip::retain_knot_export(
            &mut store,
            None,
            &selected,
            Some("private prefix; café; private suffix".as_bytes().to_vec()),
            &context(),
            limits(),
        )
        .await
        .unwrap();
        let view = read_store(&mut store, None, id, limits()).await.unwrap();
        assert!(matches!(&view.body, ClipBody::Text(text) if text == "café"));
        let document = view.document();
        assert_eq!(document.address, address(id));
        assert!(document.blocks.iter().any(
            |b| matches!(b, Block::MetadataRow { label, .. } if label.starts_with("Source anchor"))
        ));
        let request = inker::SessionSpawnRequest::new(address(id))
            .with_body(serde_json::to_string(&document).unwrap())
            .with_viewport(600, 400);
        let mut session = ClipSessionEngine.spawn(&request).unwrap();
        session.frame(600, 400);
        assert!(session.accessibility_projection().is_some());
        let mut wrong = request.clone();
        wrong.address = "mere://clip/foreign".into();
        assert!(ClipSessionEngine.spawn(&wrong).is_err());
    });
}
#[test]
fn shared_voice_clip_keeps_exact_decoder_bytes_and_typed_controls() {
    pollster::block_on(async {
        let mut store = eidetic::MemoryBackend::new();
        let selected = serde_json::from_str(include_str!(
            "../../../../gather/tests/fixtures/portable_clip/redshank.json"
        ))
        .unwrap();
        let voice = include_bytes!("../../../../gather/tests/fixtures/portable_clip/voice.wav");
        let id = gather::portable_clip::retain_redshank_export(
            &mut store,
            None,
            &selected,
            Some(voice.to_vec()),
            &context(),
            limits(),
        )
        .await
        .unwrap();
        let view = read_store(&mut store, None, id, limits()).await.unwrap();
        assert!(matches!(&view.body, ClipBody::Voice(bytes) if bytes == voice));
        let exported = export_body(&mut store, None, id, limits()).await.unwrap();
        let package: gather::portable_clip::ClipPackageV1 =
            serde_json::from_slice(&exported.bytes).unwrap();
        assert_eq!(package.clip, view.clip);
        assert_eq!(package.payloads.len(), 1);
        assert_eq!(package.payloads[0].bytes, voice);
        assert_eq!(
            request(&format!("{}/play", address(id))).unwrap(),
            Some(ClipRequest::Play(id))
        );
        assert!(request(&format!("{}?redirect=other", address(id))).is_err());
        #[cfg(not(target_arch = "wasm32"))]
        {
            let root = tempfile::tempdir().unwrap();
            let path = view.playback_path(root.path()).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), voice);
            std::fs::write(&path, b"corrupted cache").unwrap();
            assert!(view.playback_path(root.path()).is_err());
        }
    });
}

#[test]
fn selected_export_roundtrips_exact_body_and_source_without_private_backing() {
    pollster::block_on(async {
        let mut sender = eidetic::MemoryBackend::new();
        let selected = serde_json::from_str(include_str!(
            "../../../../gather/tests/fixtures/portable_clip/knot.json"
        ))
        .unwrap();
        let id = gather::portable_clip::retain_knot_export(
            &mut sender,
            None,
            &selected,
            Some("private prefix; café; private suffix".as_bytes().to_vec()),
            &context(),
            limits(),
        )
        .await
        .unwrap();
        let original = read_store(&mut sender, None, id, limits()).await.unwrap();
        let output = export_body(&mut sender, None, id, limits()).await.unwrap();
        assert_eq!(
            output.filename,
            format!("selected-clip-{}.mereclip", id.0.to_hex())
        );
        let package: gather::portable_clip::ClipPackageV1 =
            serde_json::from_slice(&output.bytes).unwrap();
        assert_eq!(package.clip, original.clip);
        assert_eq!(package.payloads.len(), 1);
        assert_eq!(package.payloads[0].bytes, "café".as_bytes());
        let wire = String::from_utf8(output.bytes).unwrap();
        assert!(!wire.contains("private_backing"));
        assert!(!wire.contains("provenance"));
        let mut receiver = eidetic::MemoryBackend::new();
        let received = gather::portable_clip::import_clip_package(
            &mut receiver,
            None,
            &package,
            &context(),
            limits(),
        )
        .await
        .unwrap();
        let reopened = read_store(&mut receiver, None, received, limits())
            .await
            .unwrap();
        assert_eq!(reopened.clip, original.clip);
        assert!(matches!(reopened.body, ClipBody::Text(body) if body == "café"));
        let mut small = limits();
        small.max_bytes = 3;
        assert!(export_body(&mut sender, None, id, small).await.is_err());
        let absent = ManifestId::from_hash(Hash::of(b"foreign"));
        assert!(
            export_body(&mut sender, None, absent, limits())
                .await
                .is_err()
        );
        let mut overflow = limits();
        overflow.max_bytes = u64::MAX;
        assert!(export_body(&mut sender, None, id, overflow).await.is_err());
    });
}

#[test]
fn disclosed_members_reopen_with_navigation_without_an_original_reader() {
    use eidetic::clip_profile::PortableClipV1;
    use gather::portable_clip::{Approval, InternalLink, PartInput};
    use image::ImageEncoder;
    pollster::block_on(async {
        let mut source = eidetic::MemoryBackend::new();
        let mut png = vec![];
        image::codecs::png::PngEncoder::new(&mut png)
            .write_image(
                &vec![55; 2400 * 4],
                2400,
                1,
                image::ExtendedColorType::Rgba8,
            )
            .unwrap();
        let clip = PortableClipV1 {
            version: 1,
            clip_id: "local".into(),
            capture_id: "local".into(),
            title: "private".into(),
            source: context().source,
            source_evidence: serde_json::json!({"hidden":"private"}),
            parts: vec![],
            anchors: vec![],
            tags: vec![],
        };
        let parts = vec![
            PartInput {
                name: "passage".into(),
                role: "highlight".into(),
                media_type: "text/plain".into(),
                bytes: b"quotation".to_vec(),
                dependencies: vec![],
            },
            PartInput {
                name: "crop".into(),
                role: "crop".into(),
                media_type: "image/png".into(),
                bytes: png,
                dependencies: vec![],
            },
        ];
        let id = gather::portable_clip::retain_clip(
            &mut source,
            None,
            clip,
            parts,
            vec![],
            &context(),
            limits(),
        )
        .await
        .unwrap();
        let approval = Approval {
            roots: vec!["passage".into(), "crop".into()],
            title: "Reading".into(),
            credit: Some("Author".into()),
            links: vec![InternalLink {
                from: "passage".into(),
                to: "crop".into(),
            }],
        };
        let package =
            gather::portable_clip::export_reviewed_clip(&mut source, None, id, &approval, limits())
                .await
                .unwrap();
        drop(source);
        let mut receiver = eidetic::MemoryBackend::new();
        let id = gather::portable_clip::import_clip_package(
            &mut receiver,
            None,
            &package,
            &context(),
            limits(),
        )
        .await
        .unwrap();
        let document = read_store(&mut receiver, None, id, limits())
            .await
            .unwrap()
            .document();
        assert_eq!(document.navigation.resolve("p0"), Some(1));
        assert_eq!(document.navigation.resolve("p1"), Some(2));
        assert!(document.navigation.is_current(&document.blocks));
        assert!(
            matches!(&document.blocks[2],Block::Image{url,..} if url.starts_with("data:image/png;base64,"))
        );
        assert!(document.blocks.iter().any(|b|matches!(b,Block::Paragraph{spans} if matches!(spans.first(), Some(InlineSpan::InPage{target,..}) if target.block==Some(2)))));
        assert!(document.blocks.iter().any(
            |b| matches!(b,Block::MetadataRow{label,value} if label=="Credit"&&value=="Author")
        ));
    });
}

#[test]
fn export_without_a_custody_adapter_refuses_a_sealed_clip() {
    struct SealedFixture;
    impl eidetic::PayloadSealer for SealedFixture {
        fn seal(
            &self,
            _: &Hash,
            bytes: &[u8],
        ) -> eidetic::Result<(Vec<u8>, eidetic::SealedBlobRef)> {
            Ok((
                bytes.iter().map(|b| b ^ 0xaa).collect(),
                eidetic::SealedBlobRef {
                    epoch: eidetic::SealEpochId([1; 16]),
                    format: "export-refusal-fixture".into(),
                },
            ))
        }
        fn unseal(
            &self,
            _: &Hash,
            _: &eidetic::SealedBlobRef,
            _: &[u8],
        ) -> eidetic::Result<Vec<u8>> {
            Err(eidetic::Error::new("fixture key unavailable"))
        }
    }
    pollster::block_on(async {
        let mut store = eidetic::MemoryBackend::new();
        let selected = serde_json::from_str(include_str!(
            "../../../../gather/tests/fixtures/portable_clip/knot.json"
        ))
        .unwrap();
        let id = gather::portable_clip::retain_knot_export(
            &mut store,
            Some(&SealedFixture),
            &selected,
            None,
            &context(),
            limits(),
        )
        .await
        .unwrap();
        assert!(export_body(&mut store, None, id, limits()).await.is_err());
        assert!(
            export_body(&mut store, Some(&SealedFixture), id, limits())
                .await
                .is_err()
        );
    });
}

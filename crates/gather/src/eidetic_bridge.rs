use crate::{
    CanonicalTextRecordV1, CanonicalTextSelectorProjection, ExtractedDocument, TextAnchor, w3c,
};
use eidetic::{
    BlobManifest, BlobSource, Hash, ManifestId, ModerationState, PrivacyClass, ProvenanceOrigin,
    ProvenanceRecord, Result, SchemaRef, Timestamp, TrustEnvelope, TrustLevel, TypedPayload,
};
use serde::{Deserialize, Serialize};

pub const FLEECE_ANNOTATION_SCHEMA_ID: &str = "mere.document-lanes.FleeceAnnotation/v1";

const FLEECE_ANNOTATION_SCHEMA_PAYLOAD: &[u8] = br#"{"format":"mere-native","schema_id":"mere.document-lanes.FleeceAnnotation/v1","body":{"version":1,"description":"A caller-identified Fleece extraction with a W3C Web Annotation target over its canonical DOM text.","required":["extraction","target","annotation"],"fields":{"extraction":{"type":"object"},"target":{"type":"object"},"annotation":{"type":"object"}}}}"#;

pub static FLEECE_ANNOTATION_SCHEMA_REF: std::sync::LazyLock<SchemaRef> =
    std::sync::LazyLock::new(|| {
        SchemaRef::from_id(ManifestId::from_hash(Hash::of(
            FLEECE_ANNOTATION_SCHEMA_PAYLOAD,
        )))
    });

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureIdentity {
    pub canonical_source: String,
    pub capture_hash: Hash,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<CaptureEvidenceV1>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence_hash: Option<Hash>,
}

impl CaptureIdentity {
    pub fn new(canonical_source: impl Into<String>, capture_hash: Hash) -> Result<Self> {
        Self::from_evidence(CaptureEvidenceV1::legacy(canonical_source, capture_hash)?)
    }

    pub fn from_resource_response(
        response: &genet_host_api::ResourceResponse,
        captured_at: Timestamp,
        dom_mode: CaptureDomMode,
        raw_manifest: Option<ManifestId>,
        replay_manifest: Option<ManifestId>,
    ) -> Result<Self> {
        Self::from_evidence(CaptureEvidenceV1::from_resource_response(
            response,
            captured_at,
            dom_mode,
            raw_manifest,
            replay_manifest,
        )?)
    }

    pub fn from_evidence(evidence: CaptureEvidenceV1) -> Result<Self> {
        evidence.validate_integrity()?;
        let evidence_hash = evidence.integrity_hash()?;
        Ok(Self {
            canonical_source: evidence.final_source.clone(),
            capture_hash: evidence.capture_hash,
            evidence: Some(evidence),
            evidence_hash: Some(evidence_hash),
        })
    }

    fn validate_integrity(&self) -> Result<()> {
        validate_canonical_source(&self.canonical_source)?;
        match (&self.evidence, self.evidence_hash) {
            (None, None) => Ok(()),
            (Some(evidence), Some(evidence_hash)) => {
                evidence.validate_integrity()?;
                if evidence.integrity_hash()? != evidence_hash
                    || evidence.final_source != self.canonical_source
                    || evidence.capture_hash != self.capture_hash
                {
                    return Err(eidetic::Error::new(
                        "capture identity does not bind its retained evidence",
                    ));
                }
                Ok(())
            },
            _ => Err(eidetic::Error::new(
                "capture evidence and its integrity hash must be retained together",
            )),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureDomMode {
    Source,
    Rendered,
    CallerSupplied,
    Unspecified,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureEvidenceV1 {
    pub version: u8,
    pub final_source: String,
    pub capture_hash: Hash,
    pub captured_at: Timestamp,
    pub response_content_type: Option<String>,
    pub dom_mode: CaptureDomMode,
    pub raw_manifest: Option<ManifestId>,
    pub replay_manifest: Option<ManifestId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FleeceExtractionRecord {
    pub capture: CaptureIdentity,
    pub canonical_text_hash: Hash,
    pub canonical_text_record: CanonicalTextRecordV1,
}

impl FleeceExtractionRecord {
    pub fn from_fleece(capture: CaptureIdentity, document: &ExtractedDocument) -> Result<Self> {
        let canonical_text_record = CanonicalTextRecordV1::from_document(document);
        canonical_text_record.validate().map_err(|error| {
            eidetic::Error::new(format!("invalid Fleece extraction record: {error}"))
        })?;
        let record = Self {
            capture,
            canonical_text_hash: Hash::of(canonical_text_record.canonical_text.as_bytes()),
            canonical_text_record,
        };
        record.validate_integrity()?;
        Ok(record)
    }

    pub fn validate_integrity(&self) -> Result<()> {
        self.capture.validate_integrity()?;
        if self.canonical_text_record.canonical_text.is_empty() {
            return Err(eidetic::Error::new(
                "canonical Fleece text must not be empty",
            ));
        }
        self.canonical_text_record.validate().map_err(|error| {
            eidetic::Error::new(format!(
                "invalid preserved Fleece extraction record: {error}"
            ))
        })?;
        let actual = Hash::of(self.canonical_text_record.canonical_text.as_bytes());
        if actual != self.canonical_text_hash {
            return Err(eidetic::Error::new(format!(
                "canonical Fleece text hash mismatch: expected {}, got {}",
                self.canonical_text_hash, actual
            )));
        }
        Ok(())
    }
}

fn validate_canonical_source(source: &str) -> Result<()> {
    url::Url::parse(source).map(|_| ()).map_err(|error| {
        eidetic::Error::new(format!("canonical source must be an absolute IRI: {error}"))
    })
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebAnnotationTarget {
    #[serde(rename = "type")]
    pub target_type: String,
    pub source: ExternalWebResource,
    pub scope: String,
    pub selector: Vec<serde_json::Value>,
    #[serde(rename = "captureHash")]
    pub capture_hash: Hash,
    #[serde(
        rename = "captureEvidenceHash",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub capture_evidence_hash: Option<Hash>,
    #[serde(rename = "canonicalTextHash")]
    pub canonical_text_hash: Hash,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalWebResource {
    #[serde(rename = "id")]
    pub id: String,
    pub format: String,
}

fn selector_json(name: &str, selector: impl Serialize) -> Result<serde_json::Value> {
    let mut value = serde_json::to_value(selector)
        .map_err(|error| eidetic::Error::new(format!("{name} selector JSON: {error}")))?;
    value.sort_all_objects();
    Ok(value)
}

impl WebAnnotationTarget {
    fn from_projection(
        extraction: &FleeceExtractionRecord,
        projection: CanonicalTextSelectorProjection,
    ) -> Result<Self> {
        if !projection.resolves_against(&extraction.canonical_text_record.canonical_text) {
            return Err(eidetic::Error::new(
                "Fleece selector projection does not resolve against canonical text",
            ));
        }
        if projection.resource_iri != extraction.canonical_text_record.canonical_text_iri {
            return Err(eidetic::Error::new(
                "Fleece selector projection names a different canonical-text resource",
            ));
        }
        let position = w3c::TextPositionSelector::from(projection.position);
        let quote = w3c::TextQuoteSelector::from(projection.quote);
        let fragment = w3c::FragmentSelector::from(projection.fragment);
        Ok(Self {
            target_type: "SpecificResource".to_owned(),
            source: ExternalWebResource {
                id: projection.resource_iri,
                format: extraction.canonical_text_record.media_type.clone(),
            },
            scope: extraction.capture.canonical_source.clone(),
            selector: vec![
                selector_json("position", position)?,
                selector_json("quote", quote)?,
                selector_json("fragment", fragment)?,
            ],
            capture_hash: extraction.capture.capture_hash,
            capture_evidence_hash: extraction.capture.evidence_hash,
            canonical_text_hash: extraction.canonical_text_hash,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WebAnnotationEnvelope {
    #[serde(rename = "@context")]
    pub context: Vec<serde_json::Value>,
    pub id: String,
    #[serde(rename = "type")]
    pub annotation_type: String,
    pub target: WebAnnotationTarget,
}

impl WebAnnotationEnvelope {
    fn from_target(target: WebAnnotationTarget) -> Self {
        let id = format!(
            "urn:eidetic:annotation:{}:{}-{}",
            target.capture_hash.to_hex(),
            target_position(&target).0,
            target_position(&target).1,
        );
        let mut bindings = serde_json::json!({
            "eidetic": "https://merely-made.org/ns/eidetic#",
            "captureHash": "eidetic:captureHash",
            "captureEvidenceHash": "eidetic:captureEvidenceHash",
            "canonicalTextHash": "eidetic:canonicalTextHash"
        });
        bindings.sort_all_objects();
        Self {
            context: vec![
                serde_json::Value::String("http://www.w3.org/ns/anno.jsonld".to_owned()),
                bindings,
            ],
            id,
            annotation_type: "Annotation".to_owned(),
            target,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FleeceAnnotationRecord {
    pub extraction: FleeceExtractionRecord,
    pub target: WebAnnotationTarget,
    pub annotation: WebAnnotationEnvelope,
}

impl TypedPayload for FleeceAnnotationRecord {
    fn schema_ref() -> SchemaRef {
        *FLEECE_ANNOTATION_SCHEMA_REF
    }
}

pub async fn bootstrap_fleece_annotation_schema(store: &mut dyn eidetic::Store) -> Result<()> {
    let id = FLEECE_ANNOTATION_SCHEMA_REF.0;
    if eidetic::manifest::load_manifest(store, id).await?.is_some() {
        return Ok(());
    }
    let content_hash = Hash::of(FLEECE_ANNOTATION_SCHEMA_PAYLOAD);
    let local_key = format!("blob:{}", content_hash.to_hex());
    store
        .put(&local_key, FLEECE_ANNOTATION_SCHEMA_PAYLOAD)
        .await?;
    eidetic::manifest::save_manifest(
        store,
        &BlobManifest {
            id,
            schema: *eidetic::META_SCHEMA_REF,
            content_hash,
            byte_size: FLEECE_ANNOTATION_SCHEMA_PAYLOAD.len() as u64,
            created_at: Timestamp::ZERO,
            last_accessed: None,
            sources: vec![BlobSource::Local { key: local_key }],
            privacy: PrivacyClass::PublicPortable,
            provenance: ProvenanceRecord {
                origin: ProvenanceOrigin::Generated,
                upstream: Vec::new(),
                tooling: Some(format!("mere-document-lanes/{}", env!("CARGO_PKG_VERSION"))),
                generated_at: Timestamp::ZERO,
            },
            trust: TrustEnvelope {
                level: TrustLevel::CheckpointAccepted,
                signatures: Vec::new(),
                moderation_state: ModerationState::Accepted,
            },
            schema_metadata: serde_json::Value::Null,
            manifest_version: BlobManifest::CURRENT_VERSION,
        },
    )
    .await
}

pub async fn save_fleece_annotation(
    store: &mut dyn eidetic::Store,
    record: &FleeceAnnotationRecord,
    now_ms: u64,
) -> Result<ManifestId> {
    record.validate_integrity()?;
    let id = eidetic::save_typed(
        store,
        record,
        Vec::new(),
        PrivacyClass::LocalOnly,
        ProvenanceRecord {
            origin: ProvenanceOrigin::Generated,
            upstream: Vec::new(),
            tooling: Some(format!(
                "mere-document-lanes-fleece/{}",
                env!("CARGO_PKG_VERSION")
            )),
            generated_at: Timestamp(now_ms),
        },
        TrustEnvelope {
            level: TrustLevel::SelfAsserted,
            signatures: Vec::new(),
            moderation_state: ModerationState::Unreviewed,
        },
        Timestamp(now_ms),
    )
    .await?;
    eidetic::ResourceCaptureStore::new(&*store)
        .record(
            &record.extraction.capture.canonical_source,
            record.extraction.capture.capture_hash,
            eidetic::CaptureContent::Acquired,
            now_ms,
        )
        .await?;
    Ok(id)
}

pub async fn load_fleece_annotation(
    store: &mut dyn eidetic::Store,
    id: ManifestId,
) -> Result<Option<FleeceAnnotationRecord>> {
    let mut fetcher = eidetic::NoFetcher;
    let Some(record) =
        eidetic::load_typed::<FleeceAnnotationRecord>(store, &mut fetcher, id).await?
    else {
        return Ok(None);
    };
    record.validate_integrity()?;
    Ok(Some(record))
}

fn anchor_from_target(target: &WebAnnotationTarget) -> Result<TextAnchor> {
    if target.selector.len() != 3 {
        return Err(eidetic::Error::new(
            "annotation target must retain fragment, position, and quote selectors",
        ));
    }
    let position: w3c::TextPositionSelector = serde_json::from_value(target.selector[0].clone())
        .map_err(|error| eidetic::Error::new(format!("position selector decode: {error}")))?;
    let quote: w3c::TextQuoteSelector = serde_json::from_value(target.selector[1].clone())
        .map_err(|error| eidetic::Error::new(format!("quote selector decode: {error}")))?;
    let fragment: w3c::FragmentSelector = serde_json::from_value(target.selector[2].clone())
        .map_err(|error| eidetic::Error::new(format!("fragment selector decode: {error}")))?;
    w3c::anchor_from_selectors(position, quote, fragment)
        .map_err(|error| eidetic::Error::new(format!("annotation target selectors: {error}")))
}

fn target_position(target: &WebAnnotationTarget) -> (u64, u64) {
    target
        .selector
        .first()
        .and_then(|value| serde_json::from_value::<w3c::TextPositionSelector>(value.clone()).ok())
        .map(|position| (position.start, position.end))
        .unwrap_or((0, 0))
}

#[cfg(test)]
#[path = "eidetic_bridge/tests.rs"]
mod tests;

#[path = "eidetic_bridge/evidence.rs"]
mod evidence;

#[path = "eidetic_bridge/annotation.rs"]
mod annotation;

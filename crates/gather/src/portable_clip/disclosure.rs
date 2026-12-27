//! Construct a public record, never serialize the retained record as a selection.
//! A private read is deliberately separate from a portable export.
use super::*;
use std::collections::VecDeque;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InternalLink {
    pub from: String,
    pub to: String,
}

/// Input IDs are local to the capture, never the outward IDs. The title and
/// credit are explicit text supplied for disclosure, not inferred from a URL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Approval {
    pub roots: Vec<String>,
    pub title: String,
    pub credit: Option<String>,
    pub links: Vec<InternalLink>,
}

impl Approval {
    pub fn anonymous(roots: &[String]) -> Self {
        Self {
            roots: roots.to_vec(),
            title: "Selected content".into(),
            credit: None,
            links: vec![],
        }
    }
}

/// IDs in this record and the public part inventory are relative to this
/// selection. No ordinals, paths or selectors in the source edition travel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectionReading {
    pub version: u32,
    pub roots: Vec<String>,
    pub links: Vec<InternalLink>,
}

/// Retaining a disclosed reading is not a transferable export capability.
/// The invited view checks the independent export grant at the source.
pub fn requires_export_grant(clip: &PortableClipV1) -> bool {
    clip.source_evidence
        .get("custody")
        .and_then(serde_json::Value::as_str)
        == Some("invited-selection/v1")
}

impl SelectionReading {
    pub fn read(clip: &PortableClipV1) -> Result<Self> {
        let value = if requires_export_grant(clip) {
            &clip.source_evidence["selection"]
        } else {
            &clip.source_evidence
        };
        let reading: Self = serde_json::from_value(value.clone())
            .map_err(|_| invalid("not a disclosed selection reading"))?;
        let available: HashSet<_> = clip.parts.iter().map(|p| &p.name).collect();
        if reading.version != 1
            || reading.roots.is_empty()
            || reading.roots.iter().collect::<HashSet<_>>().len() != reading.roots.len()
            || reading.roots.iter().any(|n| !available.contains(n))
            || reading
                .links
                .iter()
                .any(|e| !available.contains(&e.from) || !available.contains(&e.to))
        {
            return Err(invalid("invalid selection reading or undisclosed endpoint"));
        }
        Ok(reading)
    }
}

/// All selected material and the *private* return references, for a local
/// reader only. The return type is intentionally not a serializable package.
pub struct LocalClip {
    pub clip: PortableClipV1,
    pub payloads: Vec<ClipPayloadV1>,
}

pub async fn read_local_clip(
    store: &mut dyn Store,
    sealer: Option<&dyn PayloadSealer>,
    id: ManifestId,
    limits: ClipLimits,
) -> Result<LocalClip> {
    let (package, _) = load_content(store, sealer, id, None, limits).await?;
    Ok(LocalClip {
        clip: package.clip,
        payloads: package.payloads,
    })
}

/// Existing whole-clip exports include the approved native anchors of a
/// single-body native clip. Multi-part and document captures always scope.
pub async fn export_whole_clip(
    store: &mut dyn Store,
    sealer: Option<&dyn PayloadSealer>,
    id: ManifestId,
    limits: ClipLimits,
) -> Result<ClipPackageV1> {
    let (package, legacy) = load_content(store, sealer, id, None, limits).await?;
    // Re-exporting an already reviewed copy keeps its explicit credit,
    // dependency roots and internal navigation. An unreviewed private
    // record cannot use this path merely by carrying a similar label.
    if validate_reviewed_clip(&package.clip, &package, limits).is_ok() {
        return Ok(package);
    }
    let roots: Vec<_> = package.clip.parts.iter().map(|p| p.name.clone()).collect();
    legacy_export(package, legacy, &roots, limits)
}

pub(super) fn legacy_export(
    package: ClipPackageV1,
    legacy: bool,
    roots: &[String],
    limits: ClipLimits,
) -> Result<ClipPackageV1> {
    if requires_export_grant(&package.clip) {
        return Err(invalid(
            "Export this contribution through its invited collection",
        ));
    }
    if legacy {
        return Ok(package);
    }
    project(package, &Approval::anonymous(roots), limits)
}

/// Build the preview. The caller must confirm its complete inventory,
/// including every reachable dependency, before sending it.
pub async fn export_reviewed_clip(
    store: &mut dyn Store,
    sealer: Option<&dyn PayloadSealer>,
    retained_id: ManifestId,
    approval: &Approval,
    limits: ClipLimits,
) -> Result<ClipPackageV1> {
    let (package, _) =
        load_content(store, sealer, retained_id, Some(&approval.roots), limits).await?;
    project(package, approval, limits)
}

/// Validate the actual wire package against the approved outward record.
/// Payload equality alone does not protect metadata. Manifest checks bind
/// the bytes to the approved inventory without retaining a second byte copy.
pub fn validate_reviewed_clip(
    approved: &PortableClipV1,
    candidate: &ClipPackageV1,
    limits: ClipLimits,
) -> Result<()> {
    validate_package(candidate, limits)?;
    if &candidate.clip != approved {
        return Err(invalid(
            "disclosed record differs from the reviewed selection",
        ));
    }
    let mut seen = HashSet::new();
    if !approved
        .parts
        .iter()
        .map(|p| p.manifest)
        .filter(|id| seen.insert(*id))
        .eq(candidate.payloads.iter().map(|p| p.id))
    {
        return Err(invalid("payload order differs from the reviewed selection"));
    }
    let reading = SelectionReading::read(approved)?;
    let approval = Approval {
        roots: reading.roots,
        links: reading.links,
        title: approved.title.clone(),
        credit: approved.source.owner.clone(),
    };
    if scoped_record(approved, &approval, limits)? != *approved {
        return Err(invalid("selection contains unapproved metadata"));
    }
    Ok(())
}

fn project(
    mut package: ClipPackageV1,
    approval: &Approval,
    limits: ClipLimits,
) -> Result<ClipPackageV1> {
    if requires_export_grant(&package.clip) {
        return Err(invalid(
            "Export this contribution through its invited collection",
        ));
    }
    package.clip = scoped_record(&package.clip, approval, limits)?;
    // The order of payloads must not reveal the positions in the original.
    let mut by_id: HashMap<_, _> = package.payloads.into_iter().map(|p| (p.id, p)).collect();
    package.payloads = package
        .clip
        .parts
        .iter()
        .filter_map(|p| by_id.remove(&p.manifest))
        .collect();
    validate_package(&package, limits)?;
    Ok(package)
}

fn scoped_record(
    source: &PortableClipV1,
    approval: &Approval,
    limits: ClipLimits,
) -> Result<PortableClipV1> {
    if approval.title.trim().is_empty()
        || approval
            .credit
            .as_ref()
            .is_some_and(|s| s.trim().is_empty())
        || approval.roots.is_empty()
        || approval.roots.len() > limits.max_parts
        || approval.roots.iter().collect::<HashSet<_>>().len() != approval.roots.len()
        || approval.links.len() > limits.max_record_bytes
    {
        return Err(invalid("invalid selection approval"));
    }
    let inventory: HashMap<_, _> = source.parts.iter().map(|p| (&p.name, p)).collect();
    let mut order = vec![];
    let mut names = HashMap::new();
    let mut pending: VecDeque<_> = approval.roots.iter().collect();
    while let Some(key) = pending.pop_front() {
        if names.contains_key(key) {
            continue;
        }
        let part = *inventory
            .get(key)
            .ok_or_else(|| invalid("selection outside approved inventory"))?;
        names.insert(key, format!("p{}", order.len()));
        order.push(part);
        pending.extend(&part.dependencies);
    }
    let rename = |key: &String| {
        names
            .get(key)
            .cloned()
            .ok_or_else(|| invalid("link or dependency outside selection"))
    };
    let mut parts = Vec::with_capacity(order.len());
    let mut anchors = vec![];
    for p in order {
        let role = match p.role.as_str() {
            "element" | "highlight" | "crop" | "figure" | "passage" | "caption" | "asset"
            | "selected-body" | "note-body" | "segment" => p.role.as_str(),
            _ => "part",
        };
        // Parameters such as file names, external profiles and boundary
        // strings are source metadata, not the resource's media type.
        let media = p
            .media_type
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        if !matches!(
            media.as_str(),
            "text/plain"
                | "image/png"
                | "image/jpeg"
                | "image/webp"
                | "image/gif"
                | "audio/wav"
                | "audio/x-wav"
                | "audio/ogg"
                | "audio/mpeg"
                | "audio/mp4"
                | "audio/webm"
                | "video/mp4"
                | "video/webm"
                | "application/octet-stream"
                | "application/pdf"
        ) {
            return Err(invalid(
                "selection needs an inert reading for this media type",
            ));
        }
        // A timed reading carries only its own duration. Never copy the
        // track name, source offset or unselected recording duration.
        if role == "segment" {
            let (duration, rate) = segment_duration(source, &p.name)
                .ok_or_else(|| invalid("Segment has no valid local duration"))?;
            anchors.push(segment_anchor(&rename(&p.name)?, duration, rate));
        }
        parts.push(ClipPartV1 {
            name: rename(&p.name)?,
            role: role.into(),
            media_type: media,
            schema: None,
            manifest: p.manifest,
            dependencies: p.dependencies.iter().map(rename).collect::<Result<_>>()?,
        });
    }
    let reading = SelectionReading {
        version: 1,
        roots: approval.roots.iter().map(rename).collect::<Result<_>>()?,
        links: approval
            .links
            .iter()
            .map(|e| {
                Ok(InternalLink {
                    from: rename(&e.from)?,
                    to: rename(&e.to)?,
                })
            })
            .collect::<Result<_>>()?,
    };
    let mut clip = PortableClipV1 {
        version: 1,
        clip_id: String::new(),
        capture_id: String::new(),
        title: approval.title.clone(),
        source: ClipSourceV1 {
            owner: approval.credit.clone(),
            entity: String::new(),
            revision: None,
        },
        source_evidence: serde_json::to_value(reading).map_err(|e| invalid(e.to_string()))?,
        parts,
        anchors,
        tags: vec![],
    };
    let key = Hash::of(&serde_json::to_vec(&clip).map_err(|e| invalid(e.to_string()))?).to_hex();
    clip.clip_id = format!("selection:{key}");
    clip.capture_id = format!("reading:{key}");
    clip.source.entity = format!("disclosed:{key}");
    check_record(&clip, limits)?;
    Ok(clip)
}

pub fn segment_anchor(member: &str, duration: u64, rate: u64) -> ClipAnchorV1 {
    ClipAnchorV1 {
        source: member.into(),
        representation: None,
        units: "selection-time/v1".into(),
        selector: serde_json::json!({"duration":duration,"rate":rate}),
        evidence: serde_json::Value::Null,
    }
}

pub fn segment_duration(clip: &PortableClipV1, member: &str) -> Option<(u64, u64)> {
    let mut anchors = clip
        .anchors
        .iter()
        .filter(|a| a.units == "selection-time/v1" && a.source == member);
    let anchor = anchors.next()?;
    let duration = anchor.selector.get("duration")?.as_u64()?;
    let rate = anchor.selector.get("rate")?.as_u64()?;
    (duration > 0 && rate > 0 && anchors.next().is_none()).then_some((duration, rate))
}

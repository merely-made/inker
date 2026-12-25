#![doc(html_root_url = "https://docs.rs/inker/0.0.1")]

pub use document_session_api::{a11y, capabilities, page_capture, session_engine};

pub mod routing;

pub mod document;

pub mod engine;

pub mod presentation;

pub mod surface_engine;

pub use webcue;
pub mod cue;
pub mod cue_browser;

pub mod sniff;

pub mod flip;

pub mod statements;

pub use a11y::{
    A11yCapability, DocumentA11yAction, DocumentA11yActionData, DocumentA11yActionRequest,
    DocumentA11yBounds, DocumentA11yClickTarget, DocumentA11yHasPopup, DocumentA11yLive,
    DocumentA11yNode, DocumentA11yNodeId, DocumentA11yOrientation, DocumentA11yPoint,
    DocumentA11yProjection, DocumentA11yRole, DocumentA11yState, DocumentA11ySupport,
    DocumentA11ySupportError, DocumentA11yToggled,
};
pub use capabilities::{
    CapabilityStatus, DocumentCapabilities, DocumentCapabilityStatus, WebFeatureStatus,
};
pub use document::{
    Block, BlockAlignment, BlockEvaluator, BlockEvaluators, BlockPresentation, BlockProvenance,
    BlockProvenanceMap, DocumentAnchor, DocumentDiagnostic, DocumentFold, DocumentNavigation,
    DocumentProvenance, DocumentTrustState, EngineDocument, EvalOutcome, EvalOutput,
    EvaluationPolicy, FeedEnclosure, Fetched, FoldKey, FoldMarkers, FoldState, GophermapContext,
    InPageTarget, InlinePresentation, InlineSpan, MenuItemKind, MenuRow, ResolvedProvenance,
    TableAlignment, TranscludeOutcome, TransclusionPolicy, evaluate_blocks, inline_text,
    menu_fallback_blocks, parse_eval, parse_include, resolve_transclusions,
};
pub use engine::{Engine, EngineError, EngineInput, EngineRegistry};
pub use page_capture::{
    CssExtent, CssPoint, PageCaptureImageArtifact, PageCaptureOutput, PageCaptureRequest,
    PageCaptureRequestId, PageCaptureScope, PageCaptureViewportFacts,
};
pub use presentation::PresentationDeclaration;
pub use routing::{
    EngineRouteDecision, EngineRoutePolicy, EngineRouteRequest, EngineRouteRule, SurfaceContract,
    SurfaceContractMode, SurfaceTargetId, WorkspaceRouteId,
};
pub use session_engine::{
    ContentLineage, ContentReport, DocumentClip, DocumentClipArtifact, DocumentClipArtifactRole,
    DocumentFindDirection, DocumentFindMatch, DocumentFindQuery, DocumentFindReveal,
    DocumentFindState, DocumentSession, DocumentZoomState, EngineKindIndex, EngineKinds,
    OutlineEntry, SessionButtonState, SessionClick, SessionCursor, SessionEffect, SessionEngine,
    SessionError, SessionFocusDirection, SessionFormMethod, SessionFormSubmission, SessionIme,
    SessionInput, SessionInputResult, SessionKey, SessionLink, SessionModifiers,
    SessionNavigationCommand, SessionPointerButton, SessionRegistry, SessionScrollKey,
    SessionSpawnRequest, SessionTextTarget,
};
pub use sniff::sniff_content_type;
pub use statements::{LinkStatement, link_statements};
pub use surface_engine::{
    Cookie, CookieAttributeCapabilities, CookieCapabilities, CursorShape, DataTransfer,
    DataTransferItem, DragDropCapabilities, DragEvent, DragOperationSet, DragPhase,
    EngineProfileBinding, FocusReason, FrameHandleOwnership, HttpAuthenticationAnswer,
    HttpAuthenticationChallenge, HttpCredentials, HttpProtectionSpace, KeyboardEvent,
    KeyboardModifiers, MouseButton, MouseEvent, MouseEventKind, NativeSurfaceHost,
    NativeTextureHandle, NavigationEvent, OwnedSurfaceFrame, PageRequest, PermissionAnswer,
    PermissionDescriptor, PermissionRequest, PermissionState, PhysicalPosition, PointerButtons,
    PointerEvent, PointerInputCapabilities, PointerPhase, PointerType, RequestDecision,
    RequestFilter, RequestKind, SameSite, ScriptCapabilities, SurfaceAccessibilityActionRequest,
    SurfaceAccessibilityTreeId, SurfaceAccessibilityUpdate, SurfaceDownloadEvent, SurfaceEngine,
    SurfaceEngineRegistry, SurfaceError, SurfaceFrame, SurfaceImeComposition, SurfaceImeEvent,
    SurfacePopupFrame, SurfaceProducer, SurfaceRect, SurfaceSettings, SurfaceSpawnRequest,
    SurfaceSyncHandle, SurfaceTextureFormat, SurfaceWheelEvent, UserAgentRequestId,
    WebFrameTransportMode, WebMessage, WebRequestId, WebSurface, WebSurfaceCapabilities,
    WebSurfaceEvent,
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub const STAGE: &str = "pre-alpha";

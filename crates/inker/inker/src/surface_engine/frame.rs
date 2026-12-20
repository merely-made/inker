use super::*;

#[non_exhaustive]
pub enum NativeTextureHandle {
    D3d12Shared {
        handle: u64,
        ownership: FrameHandleOwnership,
    },
    IoSurface(u64),
    DmaBuf(i64),
    OwnedPayload(Box<dyn OwnedSurfaceFrame>),
}

impl fmt::Debug for NativeTextureHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::D3d12Shared { handle, ownership } => f
                .debug_struct("D3d12Shared")
                .field("handle", handle)
                .field("ownership", ownership)
                .finish(),
            Self::IoSurface(handle) => f.debug_tuple("IoSurface").field(handle).finish(),
            Self::DmaBuf(fd) => f.debug_tuple("DmaBuf").field(fd).finish(),
            Self::OwnedPayload(payload) => f.debug_tuple("OwnedPayload").field(payload).finish(),
        }
    }
}

impl NativeTextureHandle {
    pub fn into_owned_payload<T: Any>(self) -> Result<T, Self> {
        let Self::OwnedPayload(payload) = self else {
            return Err(self);
        };
        match payload.into_any().downcast::<T>() {
            Ok(payload) => Ok(*payload),
            Err(payload) => Err(Self::OwnedPayload(Box::new(OwnedAnySurfaceFrame(payload)))),
        }
    }
}

pub trait OwnedSurfaceFrame: fmt::Debug + 'static {
    fn payload_kind(&self) -> &'static str;

    fn into_any(self: Box<Self>) -> Box<dyn Any>;
}

pub(super) struct OwnedAnySurfaceFrame(Box<dyn Any>);

impl fmt::Debug for OwnedAnySurfaceFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("OwnedAnySurfaceFrame(..)")
    }
}

impl OwnedSurfaceFrame for OwnedAnySurfaceFrame {
    fn payload_kind(&self) -> &'static str {
        "unknown"
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any> {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FrameHandleOwnership {
    Borrowed,
    Transferred,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SurfaceTextureFormat {
    Rgba8Unorm,
    Rgba8UnormSrgb,
    Bgra8Unorm,
    Bgra8UnormSrgb,
    Other(String),
}

#[non_exhaustive]
#[derive(Debug)]
pub enum SurfaceSyncHandle {
    D3d12Fence { handle: u64, value: u64 },
    None,
}

#[derive(Debug)]
pub struct SurfaceFrame {
    pub texture: NativeTextureHandle,
    pub sync: SurfaceSyncHandle,
    pub width: u32,
    pub height: u32,
    pub format: SurfaceTextureFormat,
    pub resource_epoch: u64,
}

#[derive(Debug)]
pub struct SurfacePopupFrame {
    pub frame: SurfaceFrame,
    pub rect: SurfaceRect,
}

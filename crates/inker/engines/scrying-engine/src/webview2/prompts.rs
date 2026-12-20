use super::{PlatformWebSurfaceProducer, SurfaceError, WebSurfaceEvent, failure};
use inker::{
    HttpAuthenticationAnswer, HttpAuthenticationChallenge, HttpProtectionSpace, PermissionAnswer,
    PermissionDescriptor, PermissionRequest, UserAgentRequestId,
};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    rc::{Rc, Weak},
    sync::atomic::{AtomicU64, Ordering},
};
use webview2_com::{
    BasicAuthenticationRequestedEventHandler, CoTaskMemPWSTR, Microsoft::Web::WebView2::Win32::*,
    NavigationStartingEventHandler, PermissionRequestedEventHandler,
};
use windows::core::{BOOL, Interface, PCWSTR, PWSTR, Result as ComResult};

mod metadata;
use metadata::{authority, descriptor, protection_space};

type Queue = Rc<RefCell<Pending>>;
type Observer = Weak<RefCell<Pending>>;
type AuthReply = Box<dyn FnOnce(&HttpAuthenticationAnswer) -> ComResult<()>>;

fn next_request_id() -> Option<UserAgentRequestId> {
    static NEXT: AtomicU64 = AtomicU64::new(u32::MAX as u64 + 1);
    NEXT.try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
        .ok()
        .map(UserAgentRequestId::new)
}

enum Reply {
    Permission(Box<dyn FnOnce(PermissionAnswer) -> ComResult<()>>),
    Authentication(AuthReply),
}

struct Held {
    event: Option<WebSurfaceEvent>,
    reply: Reply,
}

#[derive(Default)]
struct Pending {
    entries: BTreeMap<UserAgentRequestId, Held>,
    persist_only: bool,
}

impl Pending {
    fn push(
        &mut self,
        id: UserAgentRequestId,
        reply: Reply,
        event: impl FnOnce(UserAgentRequestId) -> WebSurfaceEvent,
    ) {
        self.entries.insert(
            id,
            Held {
                event: Some(event(id)),
                reply,
            },
        );
    }

    fn poll(&mut self) -> Option<WebSurfaceEvent> {
        self.entries.values_mut().find_map(|held| held.event.take())
    }

    fn take(
        &mut self,
        id: UserAgentRequestId,
        matches: impl FnOnce(&Reply) -> bool,
    ) -> Result<Reply, SurfaceError> {
        if !self
            .entries
            .get(&id)
            .is_some_and(|held| held.event.is_none() && matches(&held.reply))
        {
            return Err(SurfaceError::InputFailed(
                "no matching WebView2 request pending".into(),
            ));
        }
        Ok(self.entries.remove(&id).expect("checked above").reply)
    }
}

struct Completion(Option<Box<dyn FnOnce() -> ComResult<()>>>);

impl Completion {
    fn new(deferral: ICoreWebView2Deferral, args: impl Interface + 'static) -> Self {
        Self(Some(Box::new(move || {
            let _args = args;
            unsafe { deferral.Complete() }
        })))
    }

    fn finish(mut self, result: ComResult<()>) -> ComResult<()> {
        let complete = self.0.take().expect("one completion");
        result.and(complete())
    }
}

impl Drop for Completion {
    fn drop(&mut self) {
        if let Some(complete) = self.0.take() {
            let _ = complete();
        }
    }
}

fn withdraw(queue: &Queue) {
    let stale = std::mem::take(&mut queue.borrow_mut().entries);
    drop(stale);
}

fn navigation(web: &ICoreWebView2, observer: Observer) -> ComResult<i64> {
    let handler = NavigationStartingEventHandler::create(Box::new(move |_, _| {
        if let Some(queue) = observer.upgrade() {
            withdraw(&queue);
        }
        Ok(())
    }));
    let mut token = 0;
    unsafe { web.add_NavigationStarting(&handler, &mut token)? };
    Ok(token)
}

fn permission(web: &ICoreWebView2, observer: Observer) -> ComResult<i64> {
    let handler = PermissionRequestedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        let Some(queue) = observer.upgrade() else {
            return Ok(());
        };
        let mut state = COREWEBVIEW2_PERMISSION_STATE_DEFAULT;
        let mut handled = BOOL::default();
        let mut uri = PWSTR::null();
        let mut kind = COREWEBVIEW2_PERMISSION_KIND_UNKNOWN_PERMISSION;
        let (id, done, origin, descriptor) = unsafe {
            args.State(&mut state)?;
            if state != COREWEBVIEW2_PERMISSION_STATE_DEFAULT {
                return Ok(());
            }
            let Ok(options) = args.cast::<ICoreWebView2PermissionRequestedEventArgs3>() else {
                queue.borrow_mut().persist_only = true;
                return Ok(());
            };
            options.Handled(&mut handled)?;
            if handled.as_bool() {
                return Ok(());
            }
            options.SetSavesInProfile(false)?;
            args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
            options.SetHandled(true)?;
            args.PermissionKind(&mut kind)?;
            args.Uri(&mut uri)?;
            let uri = CoTaskMemPWSTR::from(uri).to_string();
            let (Some(origin), Some(descriptor)) = (authority(&uri), descriptor(kind)) else {
                return Ok(());
            };
            let Some(id) = next_request_id() else {
                return Ok(());
            };
            let done = Completion::new(args.GetDeferral()?, args.clone());
            (id, done, origin, descriptor)
        };
        let reply = Reply::Permission(Box::new(move |answer| {
            let result = if answer == PermissionAnswer::Grant {
                unsafe { args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW) }
            } else {
                Ok(())
            };
            done.finish(result)
        }));
        queue.borrow_mut().push(id, reply, |id| {
            WebSurfaceEvent::PermissionRequested(PermissionRequest {
                id,
                origin,
                descriptors: vec![descriptor],
            })
        });
        Ok(())
    }));
    let mut token = 0;
    unsafe { web.add_PermissionRequested(&handler, &mut token)? };
    Ok(token)
}

fn authentication(web: &ICoreWebView2_10, observer: Observer) -> ComResult<i64> {
    let handler = BasicAuthenticationRequestedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        let Some(queue) = observer.upgrade() else {
            return Ok(());
        };
        let mut cancelled = BOOL::default();
        let (id, done, protection_space) = unsafe {
            args.Cancel(&mut cancelled)?;
            if cancelled.as_bool() {
                return Ok(());
            }
            args.SetCancel(true)?;
            let mut uri = PWSTR::null();
            args.Uri(&mut uri)?;
            let uri = CoTaskMemPWSTR::from(uri);
            let mut challenge = PWSTR::null();
            args.Challenge(&mut challenge)?;
            let challenge = CoTaskMemPWSTR::from(challenge);
            let Some(space) = protection_space(&uri.to_string(), &challenge.to_string()) else {
                return Ok(());
            };
            let Some(id) = next_request_id() else {
                return Ok(());
            };
            (
                id,
                Completion::new(args.GetDeferral()?, args.clone()),
                space,
            )
        };
        let reply = Reply::Authentication(Box::new(move |answer| {
            let result = match answer {
                HttpAuthenticationAnswer::Cancel => Ok(()),
                HttpAuthenticationAnswer::Credentials(credentials) => {
                    credentials_response(&args, credentials)
                },
            };
            done.finish(result)
        }));
        queue.borrow_mut().push(id, reply, |id| {
            WebSurfaceEvent::AuthenticationRequested(HttpAuthenticationChallenge {
                id,
                protection_space,
            })
        });
        Ok(())
    }));
    let mut token = 0;
    unsafe { web.add_BasicAuthenticationRequested(&handler, &mut token)? };
    Ok(token)
}

fn credentials_response(
    args: &ICoreWebView2BasicAuthenticationRequestedEventArgs,
    credentials: &inker::HttpCredentials,
) -> ComResult<()> {
    if credentials.username.contains('\0') || credentials.password.contains('\0') {
        return Err(windows::Win32::Foundation::E_INVALIDARG.into());
    }
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let username = wide(&credentials.username);
    let password = wide(&credentials.password);
    unsafe {
        let response = args.Response()?;
        response.SetUserName(PCWSTR(username.as_ptr()))?;
        response.SetPassword(PCWSTR(password.as_ptr()))?;
        args.SetCancel(false)
    }
}

pub struct WebViewPrompts {
    queue: Queue,
    web: ICoreWebView2,
    navigation: Option<i64>,
    permission: Option<i64>,
    authentication: Option<(ICoreWebView2_10, i64)>,
}

impl WebViewPrompts {
    #[must_use]
    pub fn new(producer: &PlatformWebSurfaceProducer) -> Self {
        let web = producer.webview().clone();
        let queue = Queue::default();
        let navigation = navigation(&web, Rc::downgrade(&queue)).ok();
        let permission = navigation.and_then(|_| permission(&web, Rc::downgrade(&queue)).ok());
        let authentication = navigation.and_then(|_| {
            let web10 = web.cast::<ICoreWebView2_10>().ok()?;
            let token = authentication(&web10, Rc::downgrade(&queue)).ok()?;
            Some((web10, token))
        });
        Self {
            queue,
            web,
            navigation,
            permission,
            authentication,
        }
    }

    #[must_use]
    pub fn permissions_available(&self) -> bool {
        self.permission.is_some() && !self.queue.borrow().persist_only
    }

    #[must_use]
    pub fn authentication_available(&self) -> bool {
        self.authentication.is_some()
    }

    pub fn poll(&mut self) -> Option<WebSurfaceEvent> {
        self.queue.borrow_mut().poll()
    }

    pub fn withdraw(&mut self) {
        withdraw(&self.queue);
    }

    pub fn answer_permission(
        &mut self,
        id: UserAgentRequestId,
        answer: PermissionAnswer,
    ) -> Result<(), SurfaceError> {
        if !self.permissions_available() {
            return Err(SurfaceError::Unsupported(
                "WebView2 permission deferral unavailable".into(),
            ));
        }
        let reply = self
            .queue
            .borrow_mut()
            .take(id, |r| matches!(r, Reply::Permission(_)))?;
        let Reply::Permission(apply) = reply else {
            unreachable!()
        };
        apply(answer).map_err(failure)
    }

    pub fn answer_http_authentication(
        &mut self,
        id: UserAgentRequestId,
        answer: &HttpAuthenticationAnswer,
    ) -> Result<(), SurfaceError> {
        if !self.authentication_available() {
            return Err(SurfaceError::Unsupported(
                "WebView2 authentication deferral unavailable".into(),
            ));
        }
        let reply = self
            .queue
            .borrow_mut()
            .take(id, |r| matches!(r, Reply::Authentication(_)))?;
        let Reply::Authentication(apply) = reply else {
            unreachable!()
        };
        apply(answer).map_err(failure)
    }
}

impl Drop for WebViewPrompts {
    fn drop(&mut self) {
        unsafe {
            if let Some(token) = self.navigation.take() {
                let _ = self.web.remove_NavigationStarting(token);
            }
            if let Some(token) = self.permission.take() {
                let _ = self.web.remove_PermissionRequested(token);
            }
            if let Some((web, token)) = self.authentication.take() {
                let _ = web.remove_BasicAuthenticationRequested(token);
            }
        }
        self.withdraw();
    }
}

#[cfg(test)]
mod tests;

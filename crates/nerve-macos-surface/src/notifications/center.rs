//! `UNUserNotificationCenter`: requests, permission, and its delegate.
//!
//! Every OS callback here arrives on a queue of the system's choosing, so each
//! one only sends an [`Event`] to the app's foreground loop.
#![allow(unsafe_code)]

use std::{ptr::NonNull, sync::Arc};

use block2::RcBlock;
use objc2::{
    AnyThread, DefinedClass, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject},
};
use objc2_foundation::{NSBundle, NSDictionary, NSError, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent, UNNotification,
    UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationResponse,
    UNNotificationSettings, UNNotificationSound, UNUserNotificationCenter,
    UNUserNotificationCenterDelegate,
};

use super::{
    Authorization, Event,
    delivery::{Banner, Center, Completion},
};

/// Where a banner keeps the job it is about.
const JOB_ID_KEY: &str = "jobId";

pub(crate) struct UserCenter {
    center: Retained<UNUserNotificationCenter>,
    /// The center holds its delegate weakly.
    _delegate: Retained<Delegate>,
    events: async_channel::Sender<Event>,
}

impl UserCenter {
    /// The center, with this app as its delegate. `None` outside an app
    /// bundle, where `UNUserNotificationCenter` raises instead of answering.
    pub(crate) fn install(events: async_channel::Sender<Event>) -> Option<Self> {
        if NSBundle::mainBundle().bundleIdentifier().is_none() {
            tracing::warn!("not running from an app bundle; OS notifications are off");
            return None;
        }
        let center = UNUserNotificationCenter::currentNotificationCenter();
        let delegate = Delegate::new(events.clone());
        center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        Some(Self {
            center,
            _delegate: delegate,
            events,
        })
    }

    /// Read the current permission; the answer arrives as an event.
    pub(crate) fn query_authorization(&self) {
        let events = self.events.clone();
        let block = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
            // SAFETY: the center passes a valid settings object for the call.
            let status = unsafe { settings.as_ref() }.authorizationStatus();
            send(&events, Event::Authorization(authorization(status)));
        });
        self.center
            .getNotificationSettingsWithCompletionHandler(&block);
    }

    /// Show the system prompt; [`Event::PromptFinished`] follows either way.
    pub(crate) fn request_authorization(&self) {
        let events = self.events.clone();
        let block = RcBlock::new(move |granted: Bool, error: *mut NSError| {
            // SAFETY: a non-null error is a valid NSError for the call.
            match unsafe { error.as_ref() } {
                Some(error) => {
                    tracing::error!(error = %error.localizedDescription(), "notification permission request failed")
                }
                None => tracing::info!(
                    granted = granted.as_bool(),
                    "notification permission answered"
                ),
            }
            send(&events, Event::PromptFinished);
        });
        let options = UNAuthorizationOptions::Alert
            | UNAuthorizationOptions::Sound
            | UNAuthorizationOptions::Badge;
        self.center
            .requestAuthorizationWithOptions_completionHandler(options, &block);
    }
}

impl Center for UserCenter {
    fn add(&self, banner: Banner, done: Arc<Completion>) {
        let request = request(&banner);
        let id = banner.id;
        let block = RcBlock::new(move |error: *mut NSError| {
            // SAFETY: a non-null error is a valid NSError for the call.
            if let Some(error) = unsafe { error.as_ref() } {
                tracing::error!(id, error = %error.localizedDescription(), "notification not shown");
            }
            done.finish(error.is_null());
        });
        self.center
            .addNotificationRequest_withCompletionHandler(&request, Some(&block));
    }
}

fn request(banner: &Banner) -> Retained<UNNotificationRequest> {
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(&banner.title));
    content.setBody(&NSString::from_str(&banner.body));
    content.setThreadIdentifier(&NSString::from_str(&banner.job_id));
    if banner.sound {
        content.setSound(Some(&UNNotificationSound::defaultSound()));
    }
    let key = NSString::from_str(JOB_ID_KEY);
    let value = NSString::from_str(&banner.job_id);
    let info = NSDictionary::<NSString, AnyObject>::from_slices(&[&*key], &[value.as_ref()]);
    // SAFETY: userInfo must be a property-list dictionary; a string-to-string
    // one is, and the cast only forgets its generic types.
    unsafe { content.setUserInfo(info.cast_unchecked()) };
    UNNotificationRequest::requestWithIdentifier_content_trigger(
        &NSString::from_str(&banner.id),
        &content,
        None,
    )
}

fn authorization(status: UNAuthorizationStatus) -> Authorization {
    match status {
        UNAuthorizationStatus::NotDetermined => Authorization::NotDetermined,
        UNAuthorizationStatus::Authorized
        | UNAuthorizationStatus::Provisional
        | UNAuthorizationStatus::Ephemeral => Authorization::Allowed,
        _ => Authorization::Denied,
    }
}

/// The job a clicked banner is about.
fn job_id(response: &UNNotificationResponse) -> Option<String> {
    let info = response.notification().request().content().userInfo();
    let key = NSString::from_str(JOB_ID_KEY);
    let value = info.objectForKey(&key)?;
    value.downcast::<NSString>().ok().map(|id| id.to_string())
}

fn send(events: &async_channel::Sender<Event>, event: Event) {
    // Closed only while the app quits; nothing is left to act on it.
    if events.try_send(event).is_err() {
        tracing::debug!("notification event after the app loop ended");
    }
}

pub(crate) struct DelegateIvars {
    events: async_channel::Sender<Event>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and Delegate does not
    // implement Drop.
    #[unsafe(super(NSObject))]
    #[name = "NerveGPUINotificationDelegate"]
    #[ivars = DelegateIvars]
    pub(crate) struct Delegate;

    // SAFETY: NSObjectProtocol has no safety requirements.
    unsafe impl NSObjectProtocol for Delegate {}

    // SAFETY: the signatures match the protocol's.
    unsafe impl UNUserNotificationCenterDelegate for Delegate {
        /// A menu bar app counts as frontmost; show banners anyway.
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _center: &UNUserNotificationCenter,
            _notification: &UNNotification,
            handler: &block2::DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            handler.call((UNNotificationPresentationOptions::Banner
                | UNNotificationPresentationOptions::Sound
                | UNNotificationPresentationOptions::List,));
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(
            &self,
            _center: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            handler: &block2::DynBlock<dyn Fn()>,
        ) {
            send(&self.ivars().events, Event::Clicked(job_id(response)));
            handler.call(());
        }
    }
);

impl Delegate {
    fn new(events: async_channel::Sender<Event>) -> Retained<Self> {
        let this = Self::alloc().set_ivars(DelegateIvars { events });
        // SAFETY: NSObject's designated initializer.
        unsafe { msg_send![super(this), init] }
    }
}

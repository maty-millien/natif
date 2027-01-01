use block2::RcBlock;
use objc2::rc::Retained;
use objc2_foundation::*;
use objc2_ui_kit::UIApplication;
use objc2_user_notifications::*;

use natif_core::{Id, Notification, When};

use crate::app::{app, later};
use crate::date::parts;
use crate::device::{self, Answer, reply};
use crate::log;

fn center() -> Retained<UNUserNotificationCenter> {
    UNUserNotificationCenter::currentNotificationCenter()
}

pub fn send(id: Id, notification: Notification) {
    device::allow_notifications(id, move |answer| {
        let notification = notification.clone();
        later(move || match answer.and_then(|_| request(&notification)) {
            Ok(request) => {
                let added = RcBlock::new(move |error: *mut NSError| {
                    let error = unsafe { error.as_ref() };
                    if let Some(error) = error {
                        log(&format!(
                            "No notification: {}",
                            error.localizedDescription()
                        ));
                    }
                    let answer = error.is_none().then(String::new);
                    reply(id, answer.ok_or("unavailable"));
                });
                center().addNotificationRequest_withCompletionHandler(&request, Some(&added));
            }
            Err(error) => reply(id, Err(error)),
        });
    });
}

fn request(notification: &Notification) -> Answer<Retained<UNNotificationRequest>> {
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(&notification.title));
    content.setBody(&NSString::from_str(&notification.body));
    content.setSound(Some(&UNNotificationSound::defaultSound()));
    if let Some(page) = &notification.page {
        let page = NSString::from_str(page);
        let info = NSDictionary::from_slices(&[ns_string!("page")], &[&*page]);
        unsafe { content.setUserInfo(info.cast_unchecked()) };
    }
    let id = NSString::from_str(&notification.id);
    let trigger = trigger(&notification.when)?;
    Ok(
        UNNotificationRequest::requestWithIdentifier_content_trigger(
            &id,
            &content,
            trigger.as_deref(),
        ),
    )
}

fn trigger(when: &When) -> Answer<Option<Retained<UNNotificationTrigger>>> {
    let (time, repeats) = match when {
        When::Now => return Ok(None),
        When::After(milliseconds) => {
            let seconds = (f64::from(*milliseconds) / 1000.0).max(0.1);
            let trigger =
                UNTimeIntervalNotificationTrigger::triggerWithTimeInterval_repeats(seconds, false);
            return Ok(Some(trigger.into_super()));
        }
        When::At(moment) => {
            let date = crate::date::moment(moment).ok_or("unavailable")?;
            if date.timeIntervalSinceNow() <= 0.0 {
                return Err("past");
            }
            (parts(&date), false)
        }
        When::Daily(time) => (hour(time).ok_or("unavailable")?, true),
        When::Weekly { day, time } => {
            let parts = hour(time).ok_or("unavailable")?;
            parts.setWeekday((day % 7 + 1).into());
            (parts, true)
        }
    };
    let trigger =
        UNCalendarNotificationTrigger::triggerWithDateMatchingComponents_repeats(&time, repeats);
    Ok(Some(trigger.into_super()))
}

fn hour(time: &str) -> Option<Retained<NSDateComponents>> {
    let (hour, minute) = time.split_once(':')?;
    let parts = NSDateComponents::new();
    parts.setHour(hour.parse().ok()?);
    parts.setMinute(minute.parse().ok()?);
    Some(parts)
}

pub fn cancel(id: Option<String>) {
    let center = center();
    match id {
        Some(id) => {
            let ids = NSArray::from_retained_slice(&[NSString::from_str(&id)]);
            center.removePendingNotificationRequestsWithIdentifiers(&ids);
            center.removeDeliveredNotificationsWithIdentifiers(&ids);
        }
        None => {
            center.removeAllPendingNotificationRequests();
            center.removeAllDeliveredNotifications();
        }
    }
}

pub fn open(response: &UNNotificationResponse) {
    let info = response.notification().request().content().userInfo();
    let page = info.objectForKey(ns_string!("page"));
    if let Some(page) = page.and_then(|page| page.downcast::<NSString>().ok()) {
        let page = page.to_string();
        later(move || natif_core::open(&page));
    }
}

pub fn push_address(id: Id) {
    app().addresses.borrow_mut().push(id);
    UIApplication::sharedApplication(app().mtm).registerForRemoteNotifications();
}

pub fn address_found(address: Answer) {
    for id in app().addresses.take() {
        reply(id, address.clone());
    }
}

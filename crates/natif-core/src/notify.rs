use crate::device::{Refusal, attempt, request};
use crate::nav::Page;
use crate::runtime::{batch, send};
use crate::{Channel, Notification, Op, When};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Day {
    Monday = 1,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl Notification {
    pub fn new(id: impl Into<String>, title: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            body: body.into(),
            page: None,
            channel: None,
            when: When::Now,
        }
    }

    pub fn opens(self, page: Page) -> Self {
        Self {
            page: Some(page.path),
            ..self
        }
    }

    pub fn channel(self, id: impl Into<String>) -> Self {
        Self {
            channel: Some(id.into()),
            ..self
        }
    }

    pub fn after(self, milliseconds: u32) -> Self {
        self.when(When::After(milliseconds))
    }

    pub fn at(self, moment: impl Into<String>) -> Self {
        self.when(When::At(moment.into()))
    }

    pub fn daily(self, time: impl Into<String>) -> Self {
        self.when(When::Daily(time.into()))
    }

    pub fn weekly(self, day: Day, time: impl Into<String>) -> Self {
        let (day, time) = (day as u8, time.into());
        self.when(When::Weekly { day, time })
    }

    fn when(self, when: When) -> Self {
        Self { when, ..self }
    }
}

impl Channel {
    pub fn urgent(self) -> Self {
        Self {
            is_urgent: true,
            ..self
        }
    }
}

pub fn channel(id: impl Into<String>, name: impl Into<String>) -> Channel {
    Channel {
        id: id.into(),
        name: name.into(),
        is_urgent: false,
    }
}

pub fn channels(channels: impl IntoIterator<Item = Channel>) {
    batch(|| send(Op::Channels(channels.into_iter().collect())));
}

pub fn notify(notification: Notification, done: impl FnOnce(Result<(), Refusal>) + 'static) {
    #[cfg(feature = "live")]
    if crate::live::was_notified(&notification) {
        let done = crate::runtime::in_scope(done);
        return crate::runtime::later(move || done(Ok(())));
    }
    attempt(|id| Op::Notify(id, notification), done);
}

pub fn cancel_notification(id: impl Into<String>) {
    let id = id.into();
    #[cfg(feature = "live")]
    crate::live::forget_notifications(Some(&id));
    batch(|| send(Op::CancelNotification(Some(id))));
}

pub fn cancel_notifications() {
    #[cfg(feature = "live")]
    crate::live::forget_notifications(None);
    batch(|| send(Op::CancelNotification(None)));
}

pub fn push_address(done: impl FnOnce(Result<String, Refusal>) + 'static) {
    request(Op::PushToken, |reply| done(reply.map_err(Refusal::from)));
}

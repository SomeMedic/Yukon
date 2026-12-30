use super::{MockUiHost, ProfileId, WindowId};

impl MockUiHost {
    pub fn set_atmosphere(&self, atmosphere: crate::fieldkit::Atmosphere) {
        self.recorded.lock().atmosphere = atmosphere;
    }

    pub fn set_minute(&self, minute: u16) {
        self.recorded.lock().landscape_minute = Some(minute);
    }

    pub fn set_private_lock(&self, scope: Option<crate::fieldkit::LockScope>) {
        self.recorded.lock().private_lock = scope;
    }

    pub fn set_cinema_video(&self, video: Option<[u16; 4]>) {
        self.recorded.lock().cinema_video = video;
    }

    pub fn set_ambient(&self, colors: [u32; 3]) {
        self.recorded.lock().ambient = Some((colors, false));
    }

    pub fn set_curtain(&self, curtain: crate::fieldkit::Curtain) {
        self.recorded.lock().curtain = Some(curtain);
    }
}

impl crate::fieldkit::WindowTools for MockUiHost {
    fn atmosphere(&self, _: &ProfileId) -> crate::fieldkit::Atmosphere {
        self.recorded.lock().atmosphere
    }

    fn landscape_minute(&self) -> Option<u16> {
        self.recorded.lock().landscape_minute
    }

    fn cinema_video(&self, _: crate::fieldkit::Origin, _: u64) -> crate::fieldkit::CinemaSample {
        let (sender, receiver) = futures::channel::oneshot::channel();
        let _ = sender.send(self.recorded.lock().cinema_video);
        receiver
    }

    fn sample_ambient(&self, _: crate::fieldkit::Origin, _: u64) -> crate::fieldkit::AmbientSample {
        let (sender, receiver) = futures::channel::oneshot::channel();
        let _ = sender.send(self.recorded.lock().ambient);
        receiver
    }

    fn private_lock(&self, _: &WindowId) -> Option<crate::fieldkit::LockScope> {
        self.recorded.lock().private_lock
    }

    fn unlock_private(&self, _: &WindowId) -> futures::channel::oneshot::Receiver<bool> {
        let (sender, receiver) = futures::channel::oneshot::channel();
        let ok = !*self.unlock_refused.lock();
        if ok {
            self.set_private_lock(None);
        }
        let _ = sender.send(ok);
        receiver
    }

    fn curtain(&self, _window: &WindowId) -> Option<crate::fieldkit::Curtain> {
        self.recorded.lock().curtain.clone()
    }

    fn end_curtain(&self) {
        self.recorded.lock().curtain = None;
    }
}

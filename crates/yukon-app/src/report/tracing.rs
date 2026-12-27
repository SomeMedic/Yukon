pub type TraceBegun = Box<dyn FnOnce(bool) + Send>;
pub type TraceEnded = Box<dyn FnOnce(Option<String>) + Send>;

pub trait EngineTracer: Send + Sync {
    fn begin(&self, done: TraceBegun);
    fn end(&self, keep: bool, done: TraceEnded);
}

pub struct MainThreadTracer {
    pub coordinator: std::sync::Weak<crate::coordinator::AppCoordinator>,
}

impl EngineTracer for MainThreadTracer {
    fn begin(&self, done: TraceBegun) {
        let Some(coordinator) = self.coordinator.upgrade() else {
            return done(false);
        };
        coordinator.post(move |c| match c.engine() {
            None => done(false),
            Some(engine) => {
                let reply = engine.begin_tracing();
                c.spawn(async move { done(reply.await.unwrap_or(false)) });
            }
        });
    }

    fn end(&self, keep: bool, done: TraceEnded) {
        let Some(coordinator) = self.coordinator.upgrade() else {
            return done(None);
        };
        coordinator.post(move |c| match c.engine() {
            None => done(None),
            Some(engine) => {
                let reply = engine.end_tracing(keep);
                c.spawn(async move { done(reply.await.ok().flatten()) });
            }
        });
    }
}

pub fn gzip_file(source: &std::path::Path, destination: &std::path::Path) -> std::io::Result<u64> {
    use std::io::Write;
    let raw = std::fs::read(source)?;
    let file = std::fs::File::create(destination)?;
    let mut encoder = flate2::write::GzEncoder::new(file, flate2::Compression::default());
    encoder.write_all(&raw)?;
    encoder.finish()?.sync_all()?;
    Ok(std::fs::metadata(destination)?.len())
}

use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};
use yukon_engine::{BrowserEngine, EngineTabId};

use crate::page_world::{PageWorld, evaluate_in_world};

const WORLD: PageWorld = PageWorld {
    name: "Yukon Split Sync",
    deadline: Duration::from_millis(2400),
};
const SCRIPT: &str = include_str!("page.js");
const CALL: &str = r#"globalThis[Symbol.for("yukon.split-sync")]?."#;

pub(super) struct Page {
    tab: EngineTabId,
    context: i64,
    token: String,
    pub start: Sample,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Sample {
    pub version: u32,
    pub ratio: Option<f64>,
}

impl Sample {
    fn parse(value: Value) -> Option<Self> {
        value.get("ratio")?;
        let sample: Self = serde_json::from_value(value).ok()?;
        sample
            .ratio
            .is_none_or(|r| (0.0..=1.0).contains(&r))
            .then_some(sample)
    }
}

impl Page {
    pub async fn open(
        engine: &dyn BrowserEngine,
        tab: EngineTabId,
        url: &str,
        serial: u64,
    ) -> Option<Self> {
        let token = serial.to_string();
        let args = json!({ "url": url, "token": token });
        let code = format!("({SCRIPT})({args})");
        let (response, context) = evaluate_in_world(engine, tab, None, WORLD, &code).await;
        let start = Sample::parse(response?)?;
        if start.version != 0 {
            return None;
        }
        Some(Self {
            tab,
            context: context?,
            token,
            start,
        })
    }

    async fn call(
        &self,
        engine: &dyn BrowserEngine,
        op: &str,
        version: u32,
        ratio: Option<f64>,
    ) -> Option<Value> {
        let expression = format!(
            r#"{CALL}("{}","{op}",{version},{})"#,
            self.token,
            json!(ratio)
        );
        let response = engine
            .devtools_call(
                self.tab,
                "Runtime.evaluate",
                Some(json!({
                    "expression": expression,
                    "contextId": self.context,
                    "awaitPromise": op == "wait",
                    "returnByValue": true,
                })),
                WORLD.deadline,
            )
            .await
            .ok()?;
        if response.get("exceptionDetails").is_some() {
            return None;
        }
        response.pointer("/result/value").cloned()
    }

    pub async fn wait(&self, engine: &dyn BrowserEngine, version: u32) -> Option<Sample> {
        let next = Sample::parse(self.call(engine, "wait", version, None).await?)?;
        (next.version >= version).then_some(next)
    }

    pub async fn apply(
        &self,
        engine: &dyn BrowserEngine,
        expected: u32,
        ratio: f64,
    ) -> Option<bool> {
        self.call(engine, "set", expected, Some(ratio))
            .await?
            .as_bool()
    }

    pub async fn stop(&self, engine: &dyn BrowserEngine) {
        let _ = self.call(engine, "stop", 0, None).await;
    }
}

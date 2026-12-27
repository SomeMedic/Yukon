use std::sync::Arc;

use serde_json::{Value, json};
use yukon_shell::{HostModule, Signature};

use super::{PluginCtx, STOPPED, options_arg, text_arg};
use crate::idle_profiles::DELETE_PROFILE_DATA;

pub const MODULE: &str = "yukon/engine";

pub(crate) fn service_refusal(service: &str) -> Option<String> {
    let Ok(name) = yukon_engine::ServiceName::new(service) else {
        return Some("service must be an engine service name".into());
    };
    if name.is_secret() || service.starts_with("ac_cli_") {
        return Some(format!("{service} isn't available to plugins"));
    }
    if service == DELETE_PROFILE_DATA {
        return Some(format!(
            "{service} isn't available to plugins; profiles.delete asks the person and deletes a profile"
        ));
    }
    None
}

pub fn module(ctx: &Arc<PluginCtx>) -> HostModule {
    let call_ctx = Arc::clone(ctx);
    let profiles_ctx = Arc::clone(ctx);
    HostModule::new(MODULE)
        .doc("Calls Yukon's Chromium and WebKit engine services directly.")
        .async_fn(
            "call",
            Signature::new()
                .param("service", "string")
                .opt_param("args", "Record<string, unknown>")
                .opt_param("options", "{ profile?: string }")
                .returns("unknown"),
            move |args, responder| {
                if !call_ctx.alive() {
                    return responder.reject(STOPPED);
                }
                let service = match text_arg(&args, 0, "service") {
                    Ok(service) => service,
                    Err(problem) => return responder.reject(problem),
                };
                if let Some(why) = service_refusal(&service) {
                    return responder.reject(why);
                }
                let payload = match args.get(1) {
                    Some(Value::Null) | None => json!({}),
                    Some(value) => value.clone(),
                };
                let options = options_arg(&args, 2);
                let profile = match options.get("profile").and_then(Value::as_str) {
                    Some(profile) if !profile.is_empty() => profile.to_owned(),
                    _ => match call_ctx.env.extension_profiles().into_iter().next() {
                        Some(profile) => profile,
                        None => return responder.reject("no engine profile is loaded"),
                    },
                };
                call_ctx
                    .audit
                    .record("engine", &format!("{service} ({profile})"));
                call_ctx.env.engine_call(
                    &profile,
                    &service,
                    payload,
                    Box::new(move |outcome| match outcome {
                        Ok(value) => responder.resolve(value),
                        Err(problem) => responder.reject(problem),
                    }),
                );
            },
        )
        .sync_fn(
            "profiles",
            Signature::new().returns("string[]"),
            move |_| {
                profiles_ctx.audit.record("engine", "profiles");
                Ok(Value::Array(
                    profiles_ctx
                        .env
                        .extension_profiles()
                        .into_iter()
                        .map(Value::String)
                        .collect(),
                ))
            },
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_services_keep_control_and_secret_operations_on_their_dedicated_paths() {
        assert!(service_refusal("ac_history_query").is_none());
        assert!(service_refusal("ac_favicons_get").is_none());
        assert!(service_refusal("ac_extensions_list").is_none());
        assert!(service_refusal("ac_passwords_list").is_none());
        for name in [
            "ac_cli_control",
            "ac_cli_token_revoke",
            "ac_cli_devtools_endpoint",
            "ac_cli_devtools_open",
            "ac_cli_devtools_send",
            "ac_cli_devtools_close",
            "ac_cli_snapshot",
            DELETE_PROFILE_DATA,
        ]
        .into_iter()
        .chain(yukon_engine::services::SECRET_SERVICES.iter().copied())
        .chain(
            yukon_engine::services::DESKTOP_SECRET_SERVICES
                .iter()
                .copied(),
        ) {
            assert!(service_refusal(name).is_some(), "{name}");
        }
        assert!(service_refusal("").is_some());
        assert!(service_refusal("bad/service").is_some());
        assert!(service_refusal(&"a".repeat(129)).is_some());
    }
}

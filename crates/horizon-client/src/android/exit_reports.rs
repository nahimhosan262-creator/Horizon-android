//! Read Android's previous-process exits off the game/UI thread.
use jni::{
    JNIEnv,
    objects::{JObject, JString, JValue},
};
use serde_json::{Value, json};
use std::{io::Write, path::Path};

fn clear<T>(env: &mut JNIEnv<'_>, value: jni::errors::Result<T>) -> Option<T> {
    match value {
        Ok(v) => Some(v),
        Err(_) => {
            let _ = env.exception_clear();
            None
        }
    }
}
fn description(env: &mut JNIEnv<'_>, item: &JObject<'_>) -> jni::errors::Result<String> {
    let text = env
        .call_method(item, "getDescription", "()Ljava/lang/String;", &[])?
        .l()?;
    if text.is_null() {
        return Ok(String::new());
    }
    Ok(env
        .get_string(&JString::from(text))?
        .to_string_lossy()
        .chars()
        .take(4096)
        .collect())
}
fn trace(
    env: &mut JNIEnv<'_>,
    item: &JObject<'_>,
    dir: &Path,
    stamp: i64,
) -> Result<Option<String>, String> {
    let stream = env
        .call_method(item, "getTraceInputStream", "()Ljava/io/InputStream;", &[])
        .and_then(|v| v.l())
        .map_err(|e| e.to_string())?;
    if stream.is_null() {
        return Ok(None);
    }
    let result = (|| -> Result<Option<String>, Box<dyn std::error::Error>> {
        let buf = env.new_byte_array(8192)?;
        let mut data = Vec::new();
        while data.len() < 1024 * 1024 {
            let n = env
                .call_method(&stream, "read", "([B)I", &[JValue::Object(&buf)])?
                .i()?;
            if n <= 0 {
                break;
            }
            if n > 8192 {
                return Err("Invalid Android trace read length".into());
            }
            let bytes = env.convert_byte_array(&buf)?;
            let count = (n as usize).min(1024 * 1024 - data.len());
            data.extend_from_slice(&bytes[..count]);
        }
        if data.is_empty() {
            return Ok(None);
        }
        let name = format!("exit-{stamp}.trace");
        std::fs::write(dir.join(&name), data)?;
        Ok(Some(name))
    })();
    // A failed read must not leave a pending exception hiding the close or the next row.
    let _ = env.exception_clear();
    let _ = env.call_method(&stream, "close", "()V", &[]);
    let _ = env.exception_clear();
    result.map_err(|e| e.to_string())
}
fn query(env: &mut JNIEnv<'_>, activity: &JObject<'_>, dir: &Path) -> jni::errors::Result<Value> {
    let sdk = env
        .get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?
        .i()?;
    let mut device = json!({"sdk":sdk,"abi":std::env::consts::ARCH});
    for field in ["MANUFACTURER", "MODEL", "HARDWARE"] {
        let result = env
            .get_static_field("android/os/Build", field, "Ljava/lang/String;")
            .and_then(|v| v.l());
        if let Some(obj) = clear(env, result)
            && !obj.is_null()
        {
            let value = env
                .get_string(&JString::from(obj))?
                .to_string_lossy()
                .into_owned();
            device[field.to_lowercase()] = value.into();
        }
    }
    let mut report = json!({"schema":2,"version":crate::backend::VERSION,
        "source_commit":option_env!("HORIZON_ANDROID_BUILD_COMMIT"),"collected_at_ms":crate::diagnostics::timestamp(),
        "device":device,"memory_note":"PSS/RSS are last OS samples in KiB; zero may mean no sample, not zero memory use.","collection_status":"unsupported_before_android_11","exits":[],
        "note":"Exit reasons are OS observations, not proof of the root cause. No trace can mean the OS did not retain one. Trace files are bounded raw system data; review before sharing."});
    if sdk < 30 {
        return Ok(report);
    }
    let name = JObject::from(env.new_string("activity")?);
    let manager = env
        .call_method(
            activity,
            "getSystemService",
            "(Ljava/lang/String;)Ljava/lang/Object;",
            &[JValue::Object(&name)],
        )?
        .l()?;
    let null = JObject::null();
    let exits = env
        .call_method(
            manager,
            "getHistoricalProcessExitReasons",
            "(Ljava/lang/String;II)Ljava/util/List;",
            &[JValue::Object(&null), JValue::Int(0), JValue::Int(8)],
        )?
        .l()?;
    let count = env
        .call_method(&exits, "size", "()I", &[])?
        .i()?
        .clamp(0, 8);
    let mut rows = Vec::new();
    for i in 0..count {
        let row = env.with_local_frame(64, |env| -> jni::errors::Result<Value> {
            let item = env.call_method(&exits,"get","(I)Ljava/lang/Object;",&[JValue::Int(i)])?.l()?;
            let stamp = env.call_method(&item,"getTimestamp","()J",&[])?.j()?;
            let reason = env.call_method(&item,"getReason","()I",&[])?.i()?;
            let status = env.call_method(&item,"getStatus","()I",&[])?.i()?;
            let mut row = json!({"timestamp_ms":stamp,"reason":reason,"reason_name":crate::diagnostics::reason_name(reason),"status":status});
            let desc = description(env, &item);
            row["description"] = clear(env, desc).unwrap_or_default().into();
            for (method, key) in [("getPss","pss_kib"),("getRss","rss_kib")] {
                let value = env.call_method(&item,method,"()J",&[]).and_then(|v| v.j());
                row[key] = clear(env,value).map_or(Value::Null, Value::from);
            }
            for (method, key) in [("getPid","pid"),("getImportance","importance")] {
                let value = env.call_method(&item,method,"()I",&[]).and_then(|v| v.i());
                row[key] = clear(env,value).map_or(Value::Null, Value::from);
            }
            if matches!(reason,4..=6) {
                match trace(env, &item, dir, stamp) {
                    Ok(file) => { row["trace_available"] = file.is_some().into(); row["trace_file"] = file.into(); }
                    Err(error) => { let _ = env.exception_clear(); row["trace_error"] = error.into(); }
                }
            }
            Ok(row)
        });
        match row {
            Ok(row) => rows.push(row),
            Err(error) => {
                let _ = env.exception_clear();
                rows.push(json!({"entry":i,"collection_error":error.to_string()}));
            }
        }
    }
    report["collection_status"] = "ok".into();
    report["exits"] = rows.into();
    Ok(report)
}

fn write_crash_report(dir: &Path) {
    let session = std::fs::read(dir.join("previous-session.json")).ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
    let exits = std::fs::read(dir.join("android-exits.json")).ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok());

    let unclean = session.as_ref()
        .is_some_and(|v| v["clean_exit"] != true);
    let previous_start = session.as_ref()
        .and_then(|v| v["start_ms"].as_u64());

    let relevant_exit = exits.as_ref()
        .and_then(|v| v["exits"].as_array())
        .and_then(|rows| rows.iter().max_by_key(|row| {
            row["timestamp_ms"].as_u64().unwrap_or(0)
        }))
        .is_some_and(|row| {
            let recent = previous_start.map_or(true, |start| {
                row["timestamp_ms"].as_u64().is_some_and(|stamp| stamp >= start)
            });
            recent && matches!(row["reason_name"].as_str(),
                Some("low_memory" | "java_crash" | "native_crash" | "anr"))
        });

    if !unclean && !relevant_exit {
        return;
    }

    let mut report = String::from(
        "HORIZON ANDROID CRASH REPORT\n\
         ============================\n\
         This report contains diagnostic clues, not a confirmed root cause.\n\n"
    );

    for (title, name) in [
        ("PREVIOUS SESSION", "previous-session.json"),
        ("ANDROID EXIT HISTORY", "android-exits.json"),
        ("PREVIOUS ANDROID ERROR", "previous-error.txt"),
        ("LAST RUST PANIC", "last-rust-panic.txt"),
        ("PREVIOUS GAME LOG", "previous-run.log"),
        ("PREVIOUS DIAGNOSTIC LOG", "previous-diagnostic.log"),
    ] {
        report.push_str(&format!("\n--- {title} ---\n"));
        match crate::diagnostics::tail(&dir.join(name), 24 * 1024) {
            Ok(data) => {
                let content = String::from_utf8_lossy(&data);
                report.push_str(&crate::diagnostics::redact(&content));
                report.push('\n');
            }
            Err(_) => report.push_str("(not available)\n"),
        }
    }

    let temp = dir.join("crash-report.txt.partial");
    if std::fs::write(&temp, report).is_ok() {
        let _ = std::fs::rename(temp, dir.join("crash-report.txt"));
    }
}

pub fn collect(home: &Path) {
    let dir = home.join("performance");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    // Preserve raw details locally; the user-requested ZIP redacts text exports.
    for (source, name) in [
        (home.join("logs/latest.log"), "previous-run.log"),
        (home.join("android-error.txt"), "previous-error.txt"),
    ] {
        if let Ok(data) = crate::diagnostics::tail(&source, 256 * 1024) {
            let _ = std::fs::write(dir.join(name), data);
        }
    }
    if let Ok(entries) = std::fs::read_dir(home.join("crash-reports")) {
        let mut files: Vec<_> = entries
            .flatten()
            .filter(|f| f.file_type().is_ok_and(|t| t.is_file()))
            .collect();
        files.sort_by_key(|f| f.file_name());
        for f in files.into_iter().rev().take(3) {
            if let Ok(data) = crate::diagnostics::tail(&f.path(), 256 * 1024) {
                let _ = std::fs::write(dir.join(f.file_name()), data);
            }
        }
    }
    let context = crate::platform::with_context(|env, activity| {
        Ok((env.get_java_vm()?, env.new_global_ref(activity)?))
    });
    let Some((vm, activity)) = context else {
        let _ = std::fs::write(
            dir.join("android-exits.json"),
            b"{\"schema\":2,\"collection_status\":\"jni_context_unavailable\"}",
        );
        write_crash_report(&dir);
        return;
    };
    let _ = std::fs::write(dir.join("android-exits.json"), json!({"schema":2,"collection_status":"pending","collected_at_ms":crate::diagnostics::timestamp()}).to_string());
    let output = dir.clone();
    let spawn = std::thread::Builder::new().name("Android exit history".into()).spawn(move || {
        let result = vm.attach_current_thread().and_then(|mut env| env.with_local_frame(32,|env|query(env,activity.as_obj(),&dir)));
        let report = result.unwrap_or_else(|e|json!({"schema":2,"collection_status":"failed","error":e.to_string(),"exits":[]}));
        if let Ok(bytes)=serde_json::to_vec_pretty(&report) { let _=std::fs::write(dir.join("android-exits.json"),bytes); }
        write_crash_report(&dir);
        if let Ok(entries)=std::fs::read_dir(&dir) {
            let mut files:Vec<_>=entries.flatten().filter(|e|e.file_name().to_string_lossy().starts_with("exit-")&&e.path().extension().is_some_and(|s|s=="trace")).collect();
            files.sort_by_key(|e|e.file_name());let excess=files.len().saturating_sub(8);
            for f in files.into_iter().take(excess){let _=std::fs::remove_file(f.path());}
        }
    });
    if let Err(error) = spawn {
        let _ = std::fs::write(
            output.join("android-exits.json"),
            json!({"schema":2,"collection_status":"worker_failed","error":error.to_string()})
                .to_string(),
        );
        write_crash_report(&output);
    }
}
pub fn install(home: &Path) {
    collect(home);
    let dir = home.join("performance");
    let old = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // Panic hooks may run immediately before abort: do not depend on the async writer.
        if let Ok(mut file) = std::fs::File::create(dir.join("last-rust-panic.txt")) {
            let _ = write!(
                file,
                "panic_timestamp_ms: {}\n{info}\n{}",
                crate::diagnostics::timestamp(),
                std::backtrace::Backtrace::force_capture()
            );
            let _ = file.sync_all();
        }
        old(info);
    }));
}
